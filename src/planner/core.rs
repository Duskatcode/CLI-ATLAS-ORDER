use std::fs;
use std::path::{Path, PathBuf};

use crate::classifier::{
    classify_extension, is_backup_name, is_loose_code, is_protected_directory_name, is_sensitive,
    sensitive_keyword_in_name,
};
use crate::projects::{detect_technology, is_note_vault, is_project, Technology};
use crate::scanner::{scan_sources, ScanEntry};
use crate::types::{ActionStatus, Categoria, FileAction};

/// A partir de este tamaño, un archivo `Ready` lleva una advertencia
/// en su `reason`: es habitual que archivos así de grandes (ISOs,
/// imágenes de VM, backups) estén referenciados por ruta absoluta
/// desde otra herramienta (un hypervisor, un script de respaldo).
/// Atlas-Order lo mueve igual si el usuario confirma, pero avisa antes.
const LARGE_FILE_THRESHOLD_BYTES: u64 = 1_000_000_000;

fn large_file_warning(size_bytes: u64) -> Option<String> {
    if size_bytes < LARGE_FILE_THRESHOLD_BYTES {
        return None;
    }

    let gb = size_bytes as f64 / 1_000_000_000.0;
    Some(format!(
        "archivo grande ({gb:.1} GB): revisa si está referenciado por ruta exacta en otra herramienta (VM, backup) antes de moverlo"
    ))
}

/// Cuántos niveles de subcarpetas "normales" (sin marcador de
/// proyecto, protegida, backup o palabra clave sensible) se abren
/// automáticamente para clasificar lo que hay adentro. Una carpeta
/// fuente (`~/Downloads`, etc.) siempre se escanea; a partir de ahí,
/// hasta esta cantidad de niveles adicionales se exploran solos.
/// Más allá del límite, la subcarpeta se reporta entera en `Review`
/// sin abrirse, igual que antes de que existiera esta recursión.
const MAX_RECURSION_DEPTH: u32 = 2;

/// Límite de seguridad para la recursión *dentro* de un contenedor
/// `Projects/` (que no cuenta contra `MAX_RECURSION_DEPTH`, ver más
/// abajo): evita una exploración sin fin ante una estructura de
/// carpetas patológica (p. ej. `Projects/Rust/Rust/Rust/...`).
const MAX_PROJECTS_CONTAINER_DEPTH: u32 = 20;

/// Escanea las carpetas fuente y construye el plan completo de
/// reubicación, explorando subcarpetas "normales" hasta
/// `MAX_RECURSION_DEPTH` niveles. No modifica el sistema de archivos:
/// solo lee.
pub fn build_plan(sources: &[PathBuf]) -> Vec<FileAction> {
    let mut actions = Vec::new();
    for source in sources {
        collect_plan(source, 0, None, &mut actions);
    }
    actions
}

/// `projects_root` es `Some(ruta)` cuando ya entramos a una carpeta
/// `Projects/` (la ruta de esa carpeta, no la del nivel actual): a
/// partir de ahí, todo lo que se encuentre se evalúa únicamente como
/// "¿es un proyecto?" — nunca se clasifica como archivo/foto/vídeo
/// suelto, y nunca se crean subcarpetas de categoría dentro de
/// `Projects/`.
fn collect_plan(
    dir: &Path,
    depth: u32,
    projects_root: Option<&Path>,
    actions: &mut Vec<FileAction>,
) {
    for entry in scan_sources(std::slice::from_ref(&dir.to_path_buf())) {
        plan_entry(entry, depth, projects_root, actions);
    }
}

fn plan_entry(
    entry: ScanEntry,
    depth: u32,
    projects_root: Option<&Path>,
    actions: &mut Vec<FileAction>,
) {
    let filename = entry
        .path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();

    if entry.is_symlink {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Review,
            ActionStatus::SkippedUnknown,
            Some("symlink: nunca se sigue por seguridad".to_string()),
        ));
        return;
    }

    if entry.is_dir {
        plan_directory(entry, &filename, depth, projects_root, actions);
        return;
    }

    if projects_root.is_some() {
        // Un archivo suelto directamente dentro de Projects/ (o de
        // una de sus subcarpetas de tecnología) nunca se clasifica
        // por extensión: Projects/ solo debería contener carpetas de
        // tecnología con proyectos adentro, así que esto se reporta
        // para que el usuario lo revise, sin proponerle un destino.
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Review,
            ActionStatus::Review,
            Some("archivo suelto dentro de Projects/: no es un proyecto".to_string()),
        ));
        return;
    }

    actions.push(plan_file(entry, &filename));
}

fn plan_directory(
    entry: ScanEntry,
    filename: &str,
    depth: u32,
    projects_root: Option<&Path>,
    actions: &mut Vec<FileAction>,
) {
    if is_backup_name(filename) {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Backups,
            ActionStatus::SkippedBackup,
            Some("carpeta de respaldo: nunca se mueve ni se reorganiza".to_string()),
        ));
        return;
    }

    // Una carpeta llamada exactamente "Projects" nunca se evalúa a sí
    // misma como "un proyecto": por definición es un contenedor (la
    // propia carpeta de destino de Atlas-Order, o una carpeta de
    // proyectos que el usuario ya tenía antes de usarlo). Tratarla
    // como proyecto la movería dentro de sí misma. Siempre se entra a
    // mirar qué hay adentro, activando el modo "dentro de Projects/"
    // para todo lo que se encuentre de ahí en adelante.
    if filename == Categoria::Projects.folder_name() {
        if depth < MAX_PROJECTS_CONTAINER_DEPTH {
            collect_plan(&entry.path, depth + 1, Some(&entry.path), actions);
        } else {
            actions.push(FileAction::new(
                entry.path,
                None,
                Categoria::Review,
                ActionStatus::Review,
                Some(
                    "carpeta de proyectos: límite de profundidad alcanzado, requiere revisión manual"
                        .to_string(),
                ),
            ));
        }
        return;
    }

    if let Some(projects_root) = projects_root {
        plan_directory_inside_projects(entry, filename, depth, projects_root, actions);
        return;
    }

    // Un vault de notas (Obsidian y similares) está versionado con
    // git, así que is_project() lo detectaría como "un proyecto" —
    // correcto en el sentido de que nunca debe reorganizarse, pero no
    // tiene tecnología ni debería proponerse moverlo a Projects/: no
    // es software. Se protege igual (nunca se toca) pero se queda
    // donde está.
    if is_note_vault(&entry.path) {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Protected,
            ActionStatus::SkippedProtected,
            Some(
                "vault de notas (versionado con git): se protege, pero no se reorganiza como proyecto de código"
                    .to_string(),
            ),
        ));
        return;
    }

    if is_project(&entry.path) {
        // El destino se calcula igual que para un archivo (dentro de
        // la fuente local), pero anidando además una subcarpeta por
        // tecnología: Projects/Rust/, Projects/Node/, etc. Nunca se
        // mueve sin confirmación individual (ver actions/executor.rs
        // y ui/state.rs), pero mostrar el destino de una vez evita
        // recalcularlo en dos lugares distintos.
        let technology = detect_technology(&entry.path);
        let destination = entry
            .source_root
            .join(Categoria::Projects.folder_name())
            .join(technology.folder_name())
            .join(filename);

        actions.push(FileAction::new(
            entry.path,
            Some(destination),
            Categoria::Projects,
            ActionStatus::SkippedProject,
            Some(format!(
                "carpeta detectada como proyecto de código ({})",
                technology.folder_name()
            )),
        ));
        return;
    }

    if is_protected_directory_name(filename) {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Protected,
            ActionStatus::SkippedProtected,
            Some(
                "carpeta con nombre de caché/dato de herramienta externa: posible dependencia por ruta absoluta"
                    .to_string(),
            ),
        ));
        return;
    }

    // Una carpeta con palabra clave sensible nunca se abre: es
    // justamente la señal de que su contenido merece que una persona
    // la mire completa, no que se disperse automáticamente.
    if let Some(keyword) = sensitive_keyword_in_name(filename) {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Review,
            ActionStatus::Review,
            Some(format!(
                "revisión recomendada: posible contenido sensible (palabra clave: '{keyword}')"
            )),
        ));
        return;
    }

    // Una carpeta que se llama exactamente igual que una categoría
    // (Images, Videos, Review, ...) y que llegó hasta aquí sin ser
    // proyecto, backup, protegida ni sensible por nombre, es casi con
    // certeza un destino que el propio Atlas-Order ya creó en una
    // aplicación anterior. Se ignora por completo: si se recursara,
    // cada `plan` volvería a proponer anidar Images/Images, etc.
    // (Esta comprobación va *después* de is_project a propósito: una
    // carpeta que el usuario ya tenía llamada "Projects" antes de usar
    // Atlas-Order, y que contiene proyectos reales, debe protegerse
    // como proyecto, no desaparecer del plan.)
    if Categoria::is_own_folder_name(filename) {
        return;
    }

    if depth < MAX_RECURSION_DEPTH {
        collect_plan(&entry.path, depth + 1, None, actions);
        return;
    }

    actions.push(FileAction::new(
        entry.path,
        None,
        Categoria::Review,
        ActionStatus::Review,
        Some(
            "carpeta sin marcadores de proyecto: límite de profundidad alcanzado, requiere revisión manual"
                .to_string(),
        ),
    ));
}

/// Una carpeta encontrada dentro de un contenedor `Projects/` (en
/// cualquier nivel). Solo hay tres desenlaces posibles: es la
/// subcarpeta de una tecnología (se entra siempre), es un proyecto
/// real (se organiza por tecnología dentro de `projects_root`), o no
/// es ninguna de las dos cosas (se reporta y no se explora más — a
/// diferencia de una carpeta "normal", aquí nunca se crean
/// subcarpetas de categoría como Images/Archives/Review).
fn plan_directory_inside_projects(
    entry: ScanEntry,
    filename: &str,
    depth: u32,
    projects_root: &Path,
    actions: &mut Vec<FileAction>,
) {
    if Technology::from_folder_name(filename).is_some() {
        if depth < MAX_PROJECTS_CONTAINER_DEPTH {
            collect_plan(&entry.path, depth + 1, Some(projects_root), actions);
        } else {
            actions.push(FileAction::new(
                entry.path,
                None,
                Categoria::Review,
                ActionStatus::Review,
                Some(
                    "carpeta de tecnología: límite de profundidad alcanzado, requiere revisión manual"
                        .to_string(),
                ),
            ));
        }
        return;
    }

    if is_note_vault(&entry.path) {
        actions.push(FileAction::new(
            entry.path,
            None,
            Categoria::Protected,
            ActionStatus::SkippedProtected,
            Some(
                "vault de notas dentro de Projects/: no es un proyecto de código, no se reorganiza por tecnología"
                    .to_string(),
            ),
        ));
        return;
    }

    if is_project(&entry.path) {
        let technology = detect_technology(&entry.path);
        let destination = projects_root.join(technology.folder_name()).join(filename);

        // Ya está en la subcarpeta de tecnología que le corresponde:
        // nada que proponer, no tiene sentido "mover" algo a donde ya
        // está.
        if destination == entry.path {
            return;
        }

        actions.push(FileAction::new(
            entry.path,
            Some(destination),
            Categoria::Projects,
            ActionStatus::SkippedProject,
            Some(format!(
                "carpeta detectada como proyecto de código ({})",
                technology.folder_name()
            )),
        ));
        return;
    }

    actions.push(FileAction::new(
        entry.path,
        None,
        Categoria::Review,
        ActionStatus::Review,
        Some(
            "carpeta dentro de Projects/ que no parece un proyecto de código: requiere revisión manual"
                .to_string(),
        ),
    ));
}

fn plan_file(entry: ScanEntry, filename: &str) -> FileAction {
    if is_backup_name(filename) {
        return FileAction::new(
            entry.path,
            None,
            Categoria::Backups,
            ActionStatus::SkippedBackup,
            Some("archivo de respaldo: nunca se mueve ni se reorganiza".to_string()),
        );
    }

    if is_sensitive(filename) {
        return FileAction::new(
            entry.path,
            None,
            Categoria::Sensitive,
            ActionStatus::SkippedSensitive,
            Some("archivo sensible: nunca se mueve automáticamente".to_string()),
        );
    }

    if is_loose_code(filename) {
        let destination = destination_for(&entry.source_root, Categoria::Review, filename);
        return finalize_file_action(
            entry,
            Categoria::Review,
            destination,
            ActionStatus::Review,
            Some("código suelto: nunca se mueve automáticamente".to_string()),
        );
    }

    let extension = Path::new(filename)
        .extension()
        .map(|ext| ext.to_string_lossy().to_string());

    let categoria = extension
        .as_deref()
        .and_then(classify_extension)
        .unwrap_or(Categoria::Review);

    let reason = if categoria == Categoria::Review {
        Some("extensión desconocida: se propone revisión manual".to_string())
    } else {
        fs::metadata(&entry.path)
            .ok()
            .and_then(|metadata| large_file_warning(metadata.len()))
    };

    let destination = destination_for(&entry.source_root, categoria, filename);
    finalize_file_action(entry, categoria, destination, ActionStatus::Ready, reason)
}

fn destination_for(source_root: &Path, categoria: Categoria, filename: &str) -> PathBuf {
    source_root.join(categoria.folder_name()).join(filename)
}

fn finalize_file_action(
    entry: ScanEntry,
    categoria: Categoria,
    destination: PathBuf,
    status: ActionStatus,
    reason: Option<String>,
) -> FileAction {
    if destination.exists() {
        return FileAction::new(
            entry.path,
            Some(destination),
            categoria,
            ActionStatus::Conflict,
            Some("ya existe un archivo con ese nombre en el destino".to_string()),
        );
    }

    FileAction::new(entry.path, Some(destination), categoria, status, reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_source(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-planner-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn archivo_conocido_queda_ready() {
        let src = temp_source("ready");
        fs::write(src.join("foto.png"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].categoria, Categoria::Images);
        assert_eq!(plan[0].status, ActionStatus::Ready);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn archivo_sensible_nunca_se_mueve() {
        let src = temp_source("sensitive");
        fs::write(src.join("id_rsa"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Sensitive);
        assert_eq!(plan[0].status, ActionStatus::SkippedSensitive);
        assert!(plan[0].destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn codigo_suelto_va_a_review_pero_no_ready() {
        let src = temp_source("loose-code");
        fs::write(src.join("main.rs"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert_eq!(plan[0].status, ActionStatus::Review);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_proyecto_se_omite() {
        let src = temp_source("project-dir");
        let project = src.join("mi-proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Projects);
        assert_eq!(plan[0].status, ActionStatus::SkippedProject);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn destino_de_proyecto_incluye_subcarpeta_de_tecnologia() {
        let src = temp_source("project-tech");
        let project = src.join("mi-proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(
            plan[0].destination,
            Some(src.join("Projects").join("Rust").join("mi-proyecto"))
        );
        assert!(plan[0].reason.as_ref().unwrap().contains("Rust"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_projects_nunca_se_trata_como_un_proyecto_en_si_misma() {
        let src = temp_source("projects-container");
        // src/Projects ya existe (destino de una aplicación anterior,
        // o carpeta que el usuario ya tenía) y contiene un proyecto
        // real adentro. "Projects" nunca debe aparecer como fuente en
        // el plan, y mucho menos proponerse un destino dentro de sí
        // misma.
        let container = src.join("Projects");
        let project = container.join("mi-proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, project);
        assert_eq!(plan[0].categoria, Categoria::Projects);
        // Sin "Projects/Projects": el contenedor ya se llama así, no
        // se vuelve a anidar.
        assert_eq!(
            plan[0].destination,
            Some(container.join("Rust").join("mi-proyecto"))
        );

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn archivo_suelto_dentro_de_projects_no_crea_subcarpeta_de_categoria() {
        let src = temp_source("projects-stray-file");
        let container = src.join("Projects");
        fs::create_dir_all(&container).unwrap();
        // Un .zip suelto directamente en Projects/: antes de esta
        // corrección, terminaba proponiendo Projects/Archives/....
        fs::write(container.join("backup.zip"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, container.join("backup.zip"));
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert!(plan[0].destination.is_none());
        assert!(plan[0]
            .reason
            .as_ref()
            .unwrap()
            .contains("no es un proyecto"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_no_proyecto_dentro_de_projects_no_se_explora_ni_se_categoriza() {
        let src = temp_source("projects-stray-dir");
        let container = src.join("Projects");
        let stray = container.join("notas-sueltas");
        fs::create_dir_all(&stray).unwrap();
        // Si esto se explorara como una carpeta normal, "foto.jpg"
        // terminaría proponiendo Projects/Images/... (antes de esta
        // corrección, exactamente ese tipo de anidado ocurría).
        fs::write(stray.join("foto.jpg"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, stray);
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert!(plan[0].destination.is_none());
        assert!(plan[0]
            .reason
            .as_ref()
            .unwrap()
            .contains("no parece un proyecto"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_no_proyecto_dentro_de_subcarpeta_de_tecnologia_se_reporta() {
        let src = temp_source("tech-stray-dir");
        let tech_dir = src.join("Projects").join("Rust");
        let stray = tech_dir.join("ejercicio-sin-cargo");
        fs::create_dir_all(&stray).unwrap();
        fs::write(stray.join("main.rs"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, stray);
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert!(plan[0].destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn proyecto_ya_en_su_subcarpeta_de_tecnologia_no_genera_ninguna_accion() {
        let src = temp_source("tech-correct");
        let project = src.join("Projects").join("Rust").join("mi-app");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        // Ya está donde debería: no tiene sentido proponer "moverlo"
        // a su propia ubicación actual.
        let plan = build_plan(std::slice::from_ref(&src));
        assert!(plan.is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_de_backup_se_omite_aunque_parezca_proyecto() {
        let src = temp_source("backup-dir");
        let backup = src.join("backup-day-zero-2026-06-11");
        fs::create_dir_all(&backup).unwrap();
        // Aunque además tuviera marcadores de proyecto adentro, la
        // categoría de backup debe ganar por ser más específica.
        fs::write(backup.join("Cargo.toml"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Backups);
        assert_eq!(plan[0].status, ActionStatus::SkippedBackup);
        assert!(plan[0].destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn archivo_de_backup_se_omite() {
        let src = temp_source("backup-file");
        fs::write(src.join("config_backup.json"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Backups);
        assert_eq!(plan[0].status, ActionStatus::SkippedBackup);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_con_palabra_clave_sensible_tiene_motivo_especifico() {
        let src = temp_source("keyword-dir");
        fs::create_dir_all(src.join("Documentos Mdental")).unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert_eq!(plan[0].status, ActionStatus::Review);
        let reason = plan[0].reason.as_ref().unwrap();
        assert!(reason.contains("posible contenido sensible"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_de_cache_externo_conocido_se_omite() {
        let src = temp_source("protected-dir");
        fs::create_dir_all(src.join("huggingface")).unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].categoria, Categoria::Protected);
        assert_eq!(plan[0].status, ActionStatus::SkippedProtected);
        assert!(plan[0].destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn archivo_grande_lleva_advertencia_pero_sigue_ready() {
        let src = temp_source("large-file");
        // Archivo disperso: reserva el tamaño sin escribir los bytes,
        // así el test no tarda ni ocupa disco real.
        let file = fs::File::create(src.join("iso.dmg")).unwrap();
        file.set_len(2_000_000_000).unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        assert_eq!(plan[0].status, ActionStatus::Ready);
        let reason = plan[0].reason.as_ref().expect("debe tener advertencia");
        assert!(reason.contains("archivo grande"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn advertencia_de_tamano_solo_aparece_sobre_el_umbral() {
        assert!(large_file_warning(999_999_999).is_none());
        assert!(large_file_warning(1_000_000_000).is_some());
    }

    #[test]
    fn recursa_en_carpetas_planas_hasta_el_limite_de_profundidad() {
        let src = temp_source("recursion");
        // src/a/b son carpetas planas (sin marcador de proyecto): se
        // exploran solas hasta 2 niveles, así que foto.png (a
        // profundidad 2) debe clasificarse individualmente.
        let nested = src.join("a").join("b");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("foto.png"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, nested.join("foto.png"));
        assert_eq!(plan[0].categoria, Categoria::Images);
        assert_eq!(plan[0].status, ActionStatus::Ready);
        assert_eq!(
            plan[0].destination,
            Some(nested.join("Images").join("foto.png"))
        );

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn deja_de_recursar_al_superar_el_limite_de_profundidad() {
        let src = temp_source("recursion-limit");
        // src/a/b/c: "c" está a profundidad 3, más allá del límite
        // (2), así que se reporta entera en Review sin abrirse.
        let too_deep = src.join("a").join("b").join("c");
        fs::create_dir_all(&too_deep).unwrap();
        fs::write(too_deep.join("foto.png"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, too_deep);
        assert_eq!(plan[0].categoria, Categoria::Review);
        assert_eq!(plan[0].status, ActionStatus::Review);
        assert!(plan[0]
            .reason
            .as_ref()
            .unwrap()
            .contains("límite de profundidad"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_con_palabra_clave_sensible_nunca_se_explora_adentro() {
        let src = temp_source("keyword-no-recurse");
        let sensitive_dir = src.join("Documentos Mdental");
        fs::create_dir_all(&sensitive_dir).unwrap();
        fs::write(sensitive_dir.join("foto.png"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        // Solo la carpeta en sí, nunca su contenido.
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, sensitive_dir);
        assert!(plan[0]
            .reason
            .as_ref()
            .unwrap()
            .contains("posible contenido sensible"));

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn proyecto_anidado_dentro_de_carpeta_plana_protege_la_carpeta_completa() {
        let src = temp_source("nested-project");
        // src/a no tiene marcador propio, pero is_project ya recorre
        // su interior en busca de marcadores (independiente de la
        // recursión del planner): al encontrar Cargo.toml adentro,
        // "a" entera se protege como proyecto y nunca se explora ni
        // se abre a mirar qué hay dentro.
        let plain = src.join("a");
        let project = plain.join("mi-proyecto");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("Cargo.toml"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].source, plain);
        assert_eq!(plan[0].categoria, Categoria::Projects);
        assert_eq!(plan[0].status, ActionStatus::SkippedProject);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn carpeta_de_categoria_propia_nunca_se_reprocesa() {
        let src = temp_source("own-category");
        // Simula el resultado de un `apply` anterior: Images/ ya
        // existe con un archivo adentro. No debe generar ninguna
        // acción (ni Review, ni recursar proponiendo Images/Images).
        let images_dir = src.join("Images");
        fs::create_dir_all(&images_dir).unwrap();
        fs::write(images_dir.join("foto.jpg"), "").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));

        assert!(plan.is_empty());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn conflicto_de_destino_se_detecta() {
        let src = temp_source("conflict");
        fs::write(src.join("foto.png"), "").unwrap();
        let dest_dir = src.join("Images");
        fs::create_dir_all(&dest_dir).unwrap();
        fs::write(dest_dir.join("foto.png"), "ya existe").unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        let file_action = plan
            .iter()
            .find(|action| action.source == src.join("foto.png"))
            .unwrap();
        assert_eq!(file_action.status, ActionStatus::Conflict);

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn vault_de_notas_suelto_se_protege_y_no_se_propone_mover_a_projects() {
        let src = temp_source("vault-loose");
        let vault = src.join("Mi Vault");
        fs::create_dir_all(vault.join(".git")).unwrap();
        fs::create_dir_all(vault.join(".obsidian")).unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        let action = plan.iter().find(|a| a.source == vault).unwrap();

        assert_eq!(action.categoria, Categoria::Protected);
        assert_eq!(action.status, ActionStatus::SkippedProtected);
        assert!(action.destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn vault_de_notas_dentro_de_projects_tambien_se_protege() {
        let src = temp_source("vault-inside-projects");
        let vault = src.join("Projects").join("Mi Vault");
        fs::create_dir_all(vault.join(".git")).unwrap();
        fs::create_dir_all(vault.join(".obsidian")).unwrap();

        let plan = build_plan(std::slice::from_ref(&src));
        let action = plan.iter().find(|a| a.source == vault).unwrap();

        assert_eq!(action.categoria, Categoria::Protected);
        assert_eq!(action.status, ActionStatus::SkippedProtected);
        assert!(action.destination.is_none());

        fs::remove_dir_all(&src).unwrap();
    }
}
