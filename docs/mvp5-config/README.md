# MVP5 — Configuración TOML

**Estado: completado para `sources` y `exclusions`. `categorías`, `colores` e `idioma` quedan explícitamente diferidos (ver "Alcance reducido" abajo).**

## Objetivo

Permitir que el usuario personalice qué carpetas analiza Atlas-Order y qué archivos ignora por completo, sin tocar código, mediante un archivo TOML.

## Cómo funciona

1. **Ubicación** — `~/.atlas-order/config.toml`. Si no existe, todos los comandos funcionan igual que antes de MVP5 (valores por defecto: `Downloads`, `Desktop`, `Documents`, sin exclusiones). Un TOML ausente, ilegible o inválido nunca rompe la herramienta: `config::load_config_from` cae a `AtlasConfig::default()` en cualquiera de esos casos, con un aviso en el segundo.

2. **Esquema** (`config/mod.rs::AtlasConfig`):
   ```toml
   sources = ["Downloads", "Desktop", "Documents"]
   exclusions = []
   ```
   - `sources`: lista de rutas. Relativas se resuelven contra `$HOME` (`config::resolve_sources`); una ruta absoluta se usa tal cual, así que el usuario puede apuntar a carpetas fuera del home si quiere.
   - `exclusions`: patrones de nombre de archivo/carpeta a ignorar por completo (ni siquiera aparecen en `scan`). Comparación exacta, o comodín simple `*` al inicio o al final (`*.tmp`, `cache_*`). Sin motor de glob completo: es intencionalmente simple.

3. **Aplicación** (`app.rs::build_configured_plan`) — todos los comandos que antes usaban `default_sources()` (`scan`, `plan`, `apply`, `duplicates`) ahora cargan la configuración, resuelven las fuentes y filtran cualquier entrada cuyo nombre coincida con una exclusión, **antes** de que el planner la clasifique. Un archivo excluido no aparece ni como `Review` ni como nada: para Atlas-Order, no existe.

4. **Comando `config`** (`app::run_config`) — si no hay `config.toml`, escribe uno con valores por defecto y comentarios explicativos (nunca sobrescribe uno existente). Después imprime las fuentes resueltas y las exclusiones activas, para que el usuario vea el efecto real de su configuración sin tener que interpretar el TOML de memoria.

## Comando

```bash
cargo run -- config   # crea config.toml si falta, muestra fuentes/exclusiones efectivas
```

Verificado manualmente con un `$HOME` temporal aislado (no se tocó `~/.atlas-order` real durante el desarrollo): con `sources = ["Downloads"]` y `exclusions = ["*.tmp"]`, `plan` solo consideró `Downloads` y un archivo `.tmp` desapareció del plan por completo.

## Módulos involucrados

`config/mod.rs` (esquema, carga, resolución de fuentes, filtro de exclusiones, plantilla por defecto), `app.rs` (`build_configured_plan` centraliza fuentes+exclusiones para todos los comandos), `cli.rs`, `main.rs`.

## Tests

- `archivo_inexistente_usa_valores_por_defecto` / `toml_invalido_cae_a_valores_por_defecto` — nunca falla por falta o error de configuración.
- `toml_valido_sobreescribe_solo_lo_declarado` — un TOML parcial (solo `exclusions`) no pierde el default de `sources` (gracias a `#[serde(default)]`).
- `resuelve_rutas_relativas_contra_home_y_deja_absolutas_intactas`.
- `exclusiones_soportan_comodin_simple` — exacto, `*sufijo`, `prefijo*`.
- `no_sobrescribe_config_existente` — la plantilla nunca pisa un archivo ya presente.

## Alcance reducido (decisión de diseño)

El master prompt menciona `categorías`, `colores` e `idioma` como ejemplos de MVP5. Se dejaron fuera de este paso a propósito:

- **`categorías`** (redefinir qué extensiones van a qué categoría) requeriría fusionar overrides del usuario con `classifier::extensions`, y sin una forma de validar/mostrar el resultado (sin TUI todavía) el valor real para el usuario es bajo comparado con el riesgo de un esquema mal diseñado que haya que romper después.
- **`colores`** e **`idioma`** no tienen ningún consumidor en el código: no hay TUI que pinte con esos colores, ni mensajes i18n que se seleccionen por idioma. Parsear esos campos ahora sería aceptar una entrada de configuración que no hace nada, lo cual es peor que no ofrecerla.

Cuando la TUI (o un sistema de mensajes localizados) exista, estos campos se añaden a `AtlasConfig` en ese momento, con un consumidor real desde el primer commit.
