# Exercício 4: Tela e desenho

Projeto novo: **`simulador/`**, ao lado de `tamagotchi/` e `firmware/` (um crate só para PC, com o simulador). O desenho do bichinho deve viver em código que **não saiba** se está no PC ou no relógio.

## Parte 1: no PC (não precisa do relógio)

1. **Decida onde mora o código de desenho.** Ele precisa ser usado pelo `simulador/` e pelo `firmware/`. Pense: ele entra no crate `tamagotchi/` (a lógica), em um crate novo, ou em cada projeto separado? Escreva uma linha com a sua escolha e o porquê. Cuidado: o crate `tamagotchi/` hoje roda no PC e no relógio. Colocar uma dependência de tela nele muda isso?
2. **Instale a dependência de sistema do simulador** (SDL2). Descubra o nome do pacote no Fedora na documentação do `embedded-graphics-simulator`, sem chutar.
3. **Escreva uma função genérica** que desenha em qualquer `DrawTarget<Color = Rgb565>` (ou o tipo de cor que você escolher). Ela recebe o que precisa para desenhar (os pontos), e devolve `Result`.
4. **Desenhe os três status** (⚡🔥💗) como quiser: barras, círculos, texto. Os valores vêm de `points_at(now)`. Decida de onde vem o `now` na simulação.
5. **Abra a janela no simulador** e confira que 240×240 cabe na tela como esperado.

## Parte 2: com o T-Watch S3

6. **Descubra os pinos** da tela no repositório oficial da LilyGO (biblioteca do T-Watch S3). Anote: CS, DC, SCLK, MOSI, backlight e (se existir) reset. **Não use** tabelas de outras placas (T-Display S3, etc.).
7. **Escolha uma versão do `mipidsi`**, abra o docs.rs dessa versão e monte a inicialização: SPI com `esp-idf-hal`, interface, driver do ST7789, tamanho 240×240, orientação, backlight.
8. **Acenda a tela** com uma cor sólida primeiro (antes de qualquer desenho). Só depois chame a **sua** função genérica da Parte 1.
9. Se a tela ficar preta ou as cores saírem erradas, leia o guia de *troubleshooting* do `mipidsi` antes de mudar o código.

## Perguntas para você responder por escrito

- Para que servem os pinos CS, DC e o backlight? O que acontece se o backlight não for ligado?
- Por que a sua função de desenho é genérica em vez de receber a tela do `mipidsi` diretamente? Que teste isso permite?
- Uma tela 240×240 em RGB565 ocupa quantos bytes inteira? Por que o `embedded-graphics` normalmente não guarda a tela toda na memória?
- Qual foi o erro de trait bound ou de lifetime que você encontrou? Qual era a **primeira** linha que importava?

## Extra (opcional)

Anime algo simples (um círculo que se move, ou uma barra que enche). O que acontece com a tela enquanto você redesenha? Como você evitaria piscar?
