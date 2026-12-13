# Exercício 3: Ambiente ESP32-S3 e primeiro firmware

Pasta nova: `firmware/`, **ao lado** de `tamagotchi/` (não dentro dele). O crate `tamagotchi/` continua sendo a lógica; o `firmware/` é só a casca que roda no relógio.

## Parte 1: no PC (não precisa do relógio)

1. **Instale as ferramentas** descritas na aula (`espup`, `ldproxy`, `cargo-generate`, `espflash`) e as dependências do sistema que faltarem (você já sabe que o `cmake` não está instalado). Rode `espup install` e descubra como o ambiente que ele prepara é carregado em cada terminal novo.
2. **Gere o projeto** com `cargo generate esp-rs/esp-idf-template cargo`, escolhendo o ESP32-S3 e a variante com `std`. Leia os arquivos gerados antes de mexer em qualquer coisa: `Cargo.toml`, `.cargo/config.toml`, `rust-toolchain.toml`, `sdkconfig.defaults`, `src/main.rs`. Anote em uma linha o que cada um faz.
3. **Compile** (`cargo build`). O primeiro build é longo.
4. **Use o seu crate**: adicione `tamagotchi` como dependência por `path`. No `main`, crie um `Tamagotchi`, e registre no log os pontos de 💗 com `log::info!`. Decida de onde vem o `now` e por quê (lembre da seção 1).
5. **Provoque dois erros de propósito** (por exemplo, uma dependência que não existe, ou um tipo errado) e, para cada um, escreva: qual é a **primeira** linha que importa, e o que o compilador está dizendo.
6. **Explique `main.rs`**: o que as duas primeiras linhas do template fazem, e o que acontece se você tirar cada uma. Tente primeiro explicar, depois verifique.

## Parte 2: com o T-Watch S3

7. Descubra como colocar o relógio em modo de gravação e se o seu usuário tem permissão na porta serial (hoje ele **não** está no grupo `dialout`, e não há porta serial presente). Use a documentação, não chute.
8. Grave e abra o monitor: `cargo run` (confira o que o `.cargo/config.toml` define em `runner`). O log do passo 4 precisa aparecer.

## Perguntas para você responder por escrito

- Qual é a diferença entre `cargo build` e `cargo run` neste projeto?
- Por que o `Instant::now()` no relógio **não** serve como horário de calendário? (Ponto de partida: a seção 2.)
- O que muda se, em vez de `std`, você escolhesse `no_std`? Cite uma coisa que você perde.

## Extra (opcional)

Veja o tamanho do binário gerado e compare `debug` com `release`. O que explica a diferença?
