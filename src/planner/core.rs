use std::fs;
use std::path::{Path, PathBuf};

use crate::classifier::{
    classify_extension, is_backup_name, is_loose_code, is_protected_directory_name, is_sensitive,
    sensitive_keyword_in_name,
};
use crate::projects::{detect_technology, is_project};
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

/// Escanea las carpetas fuente y construye el plan completo de
/// reubicación, explorando subcarpetas "normales" hasta
/// `MAX_RECURSION_DEPTH` niveles. No modifica el sistema de archivos:
/// solo lee.
pub fn build_plan(sources: &[PathBuf]) -> Vec<FileAction> {
    let mut actions = Vec::new();
    for source in sources {
        collect_plan(source, 0, &mut actions);
    }
    actions
}

fn collect_plan(dir: &Path, depth: u32, actions: &mut Vec<FileAction>) {
    for entry in scan_sources(std::slice::from_ref(&dir.to_path_buf())) {
        plan_entry(entry, depth, actions);
    }
}

fn plan_entry(entry: ScanEntry, depth: u32, actions: &mut Vec<FileAction>) {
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
        plan_directory(entry, &filename, depth, actions);
        return;
    }

    actions.push(plan_file(entry, &filename));
}

fn plan_directory(entry: ScanEntry, filename: &str, depth: u32, actions: &mut Vec<FileAction>) {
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
    // mirar qué hay adentro, para que cada proyecto real que contenga
    // se organice por tecnología de forma individual.
    if filename == Categoria::Projects.folder_name() {
        if depth < MAX_RECURSION_DEPTH {
            collect_plan(&entry.path, depth + 1, actions);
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

    if is_project(&entry.path) {
        // El destino se calcula igual que para un archivo (dentro de
        // la fuente local), pero anidando además una subcarpeta por
        // tecnología: Projects/Rust/, Projects/Node/, etc. Nunca se
        // mueve sin confirmación individual (ver actions/executor.rs
        // y ui/state.rs), pero mostrar el destino de una vez evita
        // recalcularlo en dos lugares distintos.
        let technology = detect_technology(&entry.path);
        // Si ya estamos dentro de una carpeta "Projects" (por el caso
        // de arriba), no se vuelve a anidar otra: el destino queda
        // Projects/<Tecnología>/<nombre>, no Projects/Projects/....
        let already_inside_projects = entry
            .source_root
            .file_name()
            .is_some_and(|name| name == Categoria::Projects.folder_name());
        let destination = if already_inside_projects {
            entry
                .source_root
                .join(technology.folder_name())
                .join(filename)
        } else {
            entry
                .source_root
                .join(Categoria::Projects.folder_name())
                .join(technology.folder_name())
                .join(filename)
        };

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
        collect_plan(&entry.path, depth + 1, actions);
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
}
