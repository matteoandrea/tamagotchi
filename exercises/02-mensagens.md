# Exercício 2: Mensagens entre os amuletos

Trabalhe no crate `tamagotchi/`. A lógica do bichinho (seção 1) continua como está, salvo o que você decidir mudar e justificar.

## O que construir

Um módulo novo (por exemplo `src/message.rs`, declarado no `lib.rs`) com:

1. **Mensagem de estado**: o que a raposa publica sobre si (⚡ 🔥 💗) para a coelhinha ver. Segundo o `IDEIAS.md`: "valor + horário", com número de versão.
2. **Mensagem de carinho**: o que um amuleto manda ao outro quando faz carinho. Segundo o `IDEIAS.md`: quantidade de carinhos, **tipo do gesto** (cafuné, abraço, beijinho) e horário.
3. **Codificar** cada mensagem para texto JSON e **decodificar** de volta.
4. **Um tipo de erro próprio** para tudo que pode dar errado ao decodificar.

## Regras do enunciado

- Dependências: só `serde` (com `derive`) e `serde_json`.
- O horário na mensagem **não** é `Instant`. Decida o tipo, e escreva num comentário por quê.
- O JSON recebido é **dado de fora**: não confie nele. Recusar com `Err`, nunca `panic`.
- Nenhum `unwrap()` ou `expect()` no código que processa dados de fora (nos testes pode).
- O gesto é um `enum`, não uma `String` solta.

## Perguntas que o seu código deve responder (você decide, mas deixe escrito)

- Qual é o campo de versão, e o que o decodificador faz com uma versão que não conhece?
- Que valores são inválidos (pontos, quantidade de carinhos) e quem os recusa: o `serde` sozinho ou um passo seu depois?
- Como o horário do outro (mensagem) chega ao núcleo, que hoje só entende `Instant`? Onde mora essa conversão?
- Se o broker entregar a **mesma** mensagem de carinho duas vezes (QoS 1 garante "pelo menos uma vez"), o que acontece com o 💗? Basta anotar a pergunta e a sua ideia; a implementação completa fica para a seção 6.

## Testes que você precisa escrever

Pelo menos estes cenários (nomes e forma são seus):

- ida e volta de cada tipo de mensagem;
- JSON quebrado → `Err`;
- versão desconhecida → `Err`;
- pontos acima de 100 → `Err`;
- um campo faltando → `Err`;
- gesto desconhecido → `Err`.

## Extra (opcional)

Faça o mesmo com `postcard` e compare o tamanho em bytes das duas formas para a mesma mensagem. Vale a pena trocar? O que você perde (pense em depurar uma mensagem estranha no broker)?
