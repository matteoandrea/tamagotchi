# 📖 Seção 4: Tela e desenho
**Estudo**: Amuleto Tamagotchi em Rust · **Nível**: Intermediário
**Gerada em**: 2026-12-05

---

## 🔗 De onde viemos
Na seção 3 o seu código rodou dentro do relógio, mas só falou com o **terminal do PC** (`log::info!` pela USB). A tela continuou apagada. Agora ela passa a ser o "terminal" do bichinho: o mesmo `points_at(now)` que você registrou no log vai virar **pixels**.

As seções 2 e 3 continuam 🔄 (você escolheu seguir sem `professor:done`). Os pontos `⚠️ atenção` delas (`Result`/`?`/`From`, `SystemTime` vs `Instant`, `ldproxy`/`espflash`) voltam em quizzes e pontes. Esta seção usa `Result` o tempo todo, porque cada chamada de hardware pode falhar.

---

## 🧠 Conceito

### 1. Três camadas, e quem fala com quem
Desenhar numa tela de microcontrolador não é "chamar `draw()`". São camadas, cada uma resolvendo um problema:

```
seu código        "desenhe um círculo rosa em (120,120)"
     │
embedded-graphics   sabe DESENHAR formas, texto, imagens (não sabe nada de hardware)
     │  (trait DrawTarget)
mipidsi             sabe FALAR com o chip da tela (ST7789): comandos, cores, orientação
     │  (trait de interface: SPI + pino DC)
esp-idf-hal         sabe MEXER no hardware do ESP32-S3: SPI, pinos GPIO
     │
fios                MOSI, SCK, CS, DC, backlight → tela
```

O ponto de design: o `embedded-graphics` desenha em **qualquer** coisa que implemente a trait `DrawTarget`. Isso inclui o `mipidsi` (tela real) e também um **simulador no PC** (janela SDL). Pense: que vantagem isso te dá para testar o bichinho sem o relógio na mão?

### 2. O que é uma trait genérica (o Rust desta seção)
Uma função como "desenhe o bichinho" não deveria saber se está desenhando num relógio ou numa janela do PC. Em Rust isso se expressa com **genéricos com trait bound**: a função recebe "qualquer tipo que implemente `DrawTarget`".

Esboço de leitura (não é para copiar, é para entender o formato):

```
fn desenha<D>(alvo: &mut D) -> Result<(), D::Error>
where D: DrawTarget<Color = Rgb565>
```

Perguntas para você investigar:
- O que é `D::Error`, e por que o erro faz parte da assinatura? (Lembre: desenhar numa tela real pode falhar, e o tipo de falha depende do hardware.)
- Por que o `Result` aqui é `Result<(), ...>` e o que o `?` faz dentro de uma função assim?
- Qual é a diferença entre um genérico (`<D>`) e `&mut dyn DrawTarget`? Quando cada um custa mais?

### 3. Cor e memória: RGB565
A tela é 240×240 = 57.600 pixels. Com 2 bytes por pixel (**RGB565**: 5 bits de vermelho, 6 de verde, 5 de azul), uma tela inteira em memória ocupa 115.200 bytes. Compare isso com a RAM do chip, e pense: o `embedded-graphics` costuma **não** guardar a tela inteira; ele envia pixel a pixel (ou em blocos) direto para a tela. O que você ganha e o que perde com isso? (Dica: piscar na animação.)

### 4. Como o ST7789 recebe dados
A tela conversa por **SPI**. Além dos fios de dados, há dois pinos que importam:
- **CS** (*chip select*): "estou falando com você".
- **DC** (*data/command*): o próximo byte é um **comando** ou um **dado de pixel**?
- E o **backlight**: a luz de fundo é separada. Sem acendê-la, tudo pode estar certo e a tela continuar preta.

Mais uma pegadinha comum: o ST7789 geralmente precisa de **SPI modo 3** e cores às vezes invertidas. O `mipidsi` tem um guia de problemas (*troubleshooting*) para tela preta e cores erradas. Leia antes de culpar o código.

### 5. Sprites: desenhar por forma ou por imagem?
O `IDEIAS.md` deixou essa decisão em aberto. Pense nos trade-offs antes de escolher:
- **Formas** (círculos, retângulos): pequenas na flash, fáceis de animar por código, mas trabalhosas para um desenho complexo.
- **Imagens** (pixel art 64×64 ampliada 3×): bonitas, mas ocupam flash e exigem uma ferramenta de arte.
Você não precisa decidir agora. O exercício usa formas para provar o caminho.

### 6. Lifetimes na prática
Quando você guarda a tela, o SPI ou um buffer dentro de uma struct, o Rust pergunta: **quanto tempo isso vive?** Você vai esbarrar em `'static` e em referências dentro de structs. Não decore: quando o compilador reclamar de lifetime, leia a mensagem e pergunte "quem é o dono desse dado, e por quanto tempo ele existe?".

### 7. Um aviso sobre versões
O ecossistema `mipidsi` mudou bastante de API entre versões (por exemplo, a interface do display deixou de usar `SPIInterfaceNoCS` e passou a usar um `SpiInterface` com buffer). Exemplos antigos na internet **não compilam** com as versões novas. Escolha uma versão, abra a documentação **dessa** versão no docs.rs e pare de copiar exemplos sem conferir. Eu pesquisei, e não achei um exemplo pronto que junte `esp-idf-hal`, `mipidsi` atual e `embedded-graphics` para o seu chip: você vai montar essa ponte lendo a documentação.

---

## 🌍 No mundo real
O `embedded-graphics` é a base de gráficos de boa parte dos projetos Rust embarcados com tela, de relógios caseiros a painéis de controle. A separação "desenhar" vs "falar com o chip" é a mesma ideia de uma biblioteca de gráficos desktop com *backends* diferentes: a lógica do jogo não muda quando o destino é outra janela. Empresas de IoT usam o simulador no PC para testar telas de produto antes de a placa existir.

---

## 🛠️ Exercício
> **Sua tarefa** — faça você mesmo, NÃO peça para a IA fazer:
>
> **Parte 1 (PC, sem o relógio):** desenhar o bichinho num simulador. **Parte 2 (relógio):** acender a tela e desenhar os pontos de ⚡🔥💗 que hoje só aparecem no log.
>
> **Arquivo**: `exercises/04-tela-e-desenho.md`
>
> **Critérios de sucesso** — você terminou quando:
> - [ ] Uma função de desenho **genérica** (`DrawTarget`) funciona em dois destinos: simulador no PC e tela do relógio
> - [ ] Uma tela de 240×240 mostra os três status (valor de `points_at(now)`) de forma legível
> - [ ] A tela do relógio acende, com a cor e a orientação corretas
> - [ ] Você explicou, com suas palavras, para que servem CS, DC e backlight
> - [ ] Você leu um erro de lifetime ou de trait bound do compilador e o resolveu
>
> **Travou?** → `professor:hint`
> **Pronto para revisão?** → `professor:review`
> **Terminou e entendeu?** → `professor:done`

---

## 🔗 Recursos recomendados
- [embedded-graphics (docs.rs)](https://docs.rs/embedded-graphics) — formas, texto, cores e a trait `DrawTarget`
- [embedded-graphics-simulator](https://docs.rs/embedded-graphics-simulator) — a janela no PC (precisa da SDL2 instalada)
- [mipidsi (docs.rs)](https://docs.rs/mipidsi) — o driver do ST7789; **escolha uma versão** e leia o guia de troubleshooting
- [Quick start e pinos do T-Watch S3 (LilyGO)](https://wiki.lilygo.cc/products/t-watch-series/t-watch-s3/quick-start.html) — chip e tela
- [LilyGO-T-Watch-Library](https://github.com/Xinyuan-LilyGO/LilyGO-T-Watch-S3) — o mapa oficial de pinos (confira os números aqui, não em tabelas de outras placas)
- [esp-idf-hal (SPI)](https://docs.rs/esp-idf-hal) — o módulo `spi` e os pinos GPIO
- [The Rust Book, cap. 10](https://doc.rust-lang.org/book/ch10-00-generics.html) — genéricos, traits e lifetimes
