# Jetfin

- Trabaja desde la raíz de este checkout. Identifica ticket, rama base y criterio de aceptación. El seguimiento del fork está en https://github.com/DanielAmigo/jetfin/issues/9. Verifica el estado en la rama actual.
- Mantén los cambios centrados en el ticket y compatibles con Windows y Linux. Usa commits atómicos cuando se soliciten.
- Lógica de dominio en `crates/client-core` con pruebas unitarias. Comprueba las interacciones egui con pruebas sin ventana. Para controles de música busca `show_music_transport` en `proofs/egui-gl-host/src/host.rs`.
- Para textos de interfaz usa `kattri-i18n`, IDs tipados, registro en `ids::ALL` y entradas en en-US y de-DE. Los títulos de canciones son datos.
- Itera con pruebas específicas. Antes de cada commit ejecuta `cargo test --workspace --locked`. Para validar una PR comprueba también fmt, Clippy y compilación según la CI. Distingue resultados locales, CI y reproducción real.
- Al entregar, resume comportamiento, pruebas y carencias. Mantén fuera de commits y conversaciones las credenciales y los datos privados del servidor. El destino habitual de las PR de tickets es el fork DanielAmigo/jetfin.

## Procedimiento obligatorio para tickets

Ningún ticket se implementa directamente en el checkout principal sin delegación. El orquestador:

1. Carga la skill `implement-task` (o `plan-task` si solo se pide planificar) y registra el flujo en Review Panel: `python panel.py flow jetfin <ticket> start --brief local/jetfin/briefs/<ticket>.md --base <rama-de-trabajo> --perfil completo` desde `C:/Users/danie/Desktop/Workspace/review-panel`.
2. Delegación secuencial con un solo escritor: `jetfin-scout` (lectura) → `jetfin-implementer` (único que edita y commitea localmente) → `jetfin-verifier` (gates) → `jetfin-reviewer` (contexto nuevo, sin el razonamiento del implementador). Cada fase se registra con `flow ... submit --rev N --role <rol> --outcome done --note ... --evidence ...`. Nunca inventes evidencia.
3. Nunca push ni PR sin autorización explícita del usuario. El implementer nunca hace push ni abre PRs.
4. Si un subagente no está disponible, asume explícitamente los roles locales y deja la revisión independiente bloqueada hasta disponer de otro revisor; no simules una revisión independiente.
5. Gates obligatorias antes de entregar: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`, `cargo test --workspace --locked`. Distingue resultado local, CI y reproducción real.
