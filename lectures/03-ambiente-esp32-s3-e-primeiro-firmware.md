# 📖 Seção 3: Ambiente ESP32-S3 e primeiro firmware
**Estudo**: Amuleto Tamagotchi em Rust · **Nível**: Intermediário
**Gerada em**: 2026-12-01

---

## 🔗 De onde viemos
Até aqui o seu código só rodou no PC, com `cargo test`. Agora ele vai ser **compilado para outro computador**, com outra CPU, e gravado nele. A seção 2 continua 🔄 (você pulou o `professor:done`), então fica registrado: `Result`/`?`/`From` e a diferença entre `SystemTime` e `Instant` ainda estão sem explicação sua. Eles voltam nesta seção, porque o firmware vai precisar tratar erros de verdade.

---

## 🧠 Conceito

Esta seção tem duas metades. A **primeira roda toda no PC** (instalar, gerar, compilar). A **segunda precisa do T-Watch S3**. Se ele ainda não chegou, faça só a primeira.

### 1. Compilação cruzada (*cross-compilation*)
Seu PC é x86_64; o ESP32-S3 tem uma CPU **Xtensa**. O compilador precisa gerar código para uma máquina que não é a que está rodando. O Rust descreve cada combinação CPU + sistema por um *target triple*. O do seu relógio é `xtensa-esp32s3-espidf`.

```
seu PC (x86_64)                      relógio (Xtensa LX7)
  cargo build ──► código Xtensa ──► espflash ──► memória flash
                                         ◄── log pela USB (monitor)
```

### 2. Por que existe uma toolchain "especial"
O Xtensa não está no LLVM oficial, então o Rust padrão não gera código para ele. A Espressif mantém uma versão própria do compilador, instalada pela ferramenta **`espup`** (canal `esp` do `rustup`). Esse é o preço do Xtensa; chips ESP32 mais novos, de arquitetura RISC-V, não precisam disso. Vale ler o porquê no [livro oficial](https://docs.espressif.com/projects/rust/book/installation/std-requirements.html).

### 3. O que significa `std` aqui
Existem dois estilos de Rust embarcado:
- **`no_std`**: sem sistema operacional; você fala direto com o hardware.
- **`std`** (o escolhido no `IDEIAS.md`): por baixo roda o **ESP-IDF**, o SDK da Espressif em C, com o sistema FreeRTOS. Daí vêm `std::thread`, `Instant`, Wi-Fi, MQTT com TLS e sono profundo prontos.

Pense: o que você ganha e o que paga com `std`? (Dica: tamanho do binário, tempo de build, e o fato de que parte do seu "programa" é código C que você não escreveu.) O seu crate `tamagotchi` já usa `std` (`Instant`, `VecDeque`), então ele deve compilar para o relógio sem mudanças. Confirme, não presuma.

### 4. As ferramentas, e o que cada uma faz
Antes de instalar, descubra o papel de cada uma (um parágrafo seu cada, no exercício):
- `espup`: ?
- `ldproxy`: ? (pista: o linker do ESP-IDF não é o do Rust)
- `cargo-generate` + [`esp-idf-template`](https://github.com/esp-rs/esp-idf-template): ?
- `espflash`: ?

Há também dependências do sistema (CMake, libudev, Python...). No Fedora, o `cmake` hoje **não está instalado** na sua máquina. As instruções gerais estão na [página do template](https://github.com/esp-rs/esp-idf-template); confira os nomes dos pacotes na documentação da Espressif para o Fedora em vez de confiar em lista de memória.

### 5. O primeiro `main` embarcado
O projeto gerado pelo template traz um `main.rs` curto com duas linhas que parecem mágica (`link_patches` e o *logger*). Não as apague. Parte do exercício é descobrir **o que acontece se você tirar cada uma** e por quê.

### 6. Ler erros do compilador
O Rust embarcado dá erros longos e estranhos (linker, versão de edição, *feature* faltando). A habilidade desta seção é ler: achar a **primeira** linha `error`, ignorar o ruído, e entender o que o compilador pede. O seu crate usa `edition = "2024"`; a toolchain `esp` pode ou não aceitar. Não sei, não verifiquei. Se reclamar, é um erro real para você ler e resolver.

### 7. Um aviso sobre tempo
O primeiro build baixa e compila o ESP-IDF inteiro. Pode levar muitos minutos e usar vários GB de disco. As próximas compilações são rápidas. Não é travamento.

---

## 🌍 No mundo real
A Espressif usa Rust internamente em ferramentas e mantém oficialmente o `esp-hal` (modo `no_std`) e o suporte a `std` sobre o ESP-IDF, o caminho que o seu projeto segue. Muitos produtos de IoT em escala usam o ESP32 como "cérebro" barato com Wi-Fi, e escolher `std` + ESP-IDF é parecido com escolher um framework web completo em vez de montar tudo à mão: você troca controle fino por velocidade de desenvolvimento.

---

## 🛠️ Exercício
> **Sua tarefa** — faça você mesmo, NÃO peça para a IA fazer:
>
> Montar o ambiente, gerar um projeto `firmware/` para ESP32-S3 ao lado do crate `tamagotchi/`, usar o seu crate como dependência, compilar, e (com o relógio) gravar e ver o log. O enunciado completo está no arquivo abaixo.
>
> **Arquivo**: `exercises/03-primeiro-firmware.md`
>
> **Critérios de sucesso** — você terminou quando:
> - [ ] `cargo build` do `firmware/` termina sem erro para o target `xtensa-esp32s3-espidf`
> - [ ] O `firmware/` depende do seu crate `tamagotchi` (por `path`) e o `main` cria um `Tamagotchi` e registra os pontos de 💗 no log
> - [ ] Você provocou **dois** erros de compilação de propósito e explicou cada um com suas palavras
> - [ ] Você escreveu o que cada ferramenta (`espup`, `ldproxy`, `cargo-generate`, `espflash`) faz
> - [ ] *(só com o relógio)* o log aparece no terminal depois de gravar
>
> **Travou?** → `professor:hint`
> **Pronto para revisão?** → `professor:review`
> **Terminou e entendeu?** → `professor:done`

---

## 🔗 Recursos recomendados
- [The Rust on ESP Book](https://docs.espressif.com/projects/rust/book/) — o guia oficial; leia "Installation" e "Writing your own application"
- [esp-idf-template](https://github.com/esp-rs/esp-idf-template) — o gerador de projeto e a lista de pré-requisitos
- [esp-idf-svc](https://github.com/esp-rs/esp-idf-svc) — os serviços (Wi-Fi, MQTT, NVS...) que você vai usar nas próximas seções
- [Quick start do T-Watch S3 (LilyGO)](https://wiki.lilygo.cc/products/t-watch-series/t-watch-s3/quick-start.html) — chip, PMU AXP2101 e tela ST7789; o mapa de pinos fica na biblioteca oficial deles (você vai precisar na seção 4)
- [The Rust Book, cap. 1 e 3](https://doc.rust-lang.org/book/) — Cargo, dependências por `path` e `Cargo.toml`
