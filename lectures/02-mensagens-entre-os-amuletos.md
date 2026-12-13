# 📖 Seção 2: Mensagens entre os amuletos
**Estudo**: Amuleto Tamagotchi em Rust · **Nível**: Intermediário
**Gerada em**: 2026-11-30

---

## 🔗 De onde viemos
Na seção 1 o bichinho aprendeu a decair e a receber carinho, mas vive sozinho dentro de um único programa. Agora ele precisa **sair da memória**: virar bytes que atravessam a internet e voltar a ser um valor Rust no outro amuleto. E aparece uma pergunta que a seção 1 deixou em aberto: o `Instant` que você usou como horário **não existe fora do seu programa**.

---

## 🧠 Conceito

Seções 1 e 2 rodam no PC. Esta aula não tem rede: só define **o que viaja** e **como se lê com segurança o que chegou**. O MQTT entra na seção 6 e vai transportar exatamente estes bytes.

### 1. Crates e dependências
Até agora o seu crate não tinha dependências. Uma *crate* é um pacote Rust; as públicas ficam em [crates.io](https://crates.io). Para adicionar:

```
cargo add serde --features derive
cargo add serde_json
```

Isso edita o `Cargo.toml`. O `serde` define a *ideia* de serializar (transformar um valor em texto/bytes e voltar); o `serde_json` é um *formato* que usa essa ideia. Trocar de formato depois (por exemplo `postcard`, binário e compacto) mexe pouco no resto, e é por isso que o `IDEIAS.md` deixou "JSON ou postcard" em aberto.

### 2. Traits e `#[derive]`
Um *trait* é um conjunto de capacidades que um tipo declara ter, parecido com interface em outras linguagens. `#[derive(...)]` pede ao compilador que escreva a implementação por você:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Ponto {
    x: i32,
    y: i32,
}
```

- `Debug` permite imprimir com `{:?}`. `PartialEq` permite comparar com `==` e `assert_eq!` (os testes precisam dos dois).
- `Serialize` e `Deserialize` são os traits do serde.

Ida e volta (exemplo sem relação com o seu exercício):

```rust
let texto = serde_json::to_string(&Ponto { x: 1, y: 2 })?; // {"x":1,"y":2}
let de_volta: Ponto = serde_json::from_str(&texto)?;
```

Repare no `?` e no tipo anotado em `de_volta`. Os dois são o centro desta aula.

### 3. `Result` e o operador `?`
Na seção 1 você viu `Option` e `Result` de relance. Aqui eles são o dia a dia: **tudo que vem de fora pode estar errado**. Quem chama `from_str` com texto quebrado não recebe um crash, recebe `Err(...)`.

```rust
fn ler(texto: &str) -> Result<Ponto, serde_json::Error> {
    let p = serde_json::from_str(texto)?; // se for Err, sai da função devolvendo o Err
    Ok(p)
}
```

O `?` é "se for erro, devolva-o a quem me chamou; se for ok, me dê o valor". Ele só funciona numa função que também devolve `Result` (ou `Option`). Perguntas para você pensar: o que `unwrap()` faz diante de um `Err`? Por que ele seria perigoso num firmware que roda no seu bolso?

### 4. Erros próprios
Sua função vai falhar por motivos diferentes: JSON malformado, versão que você não conhece, pontos fora de 0–100. Um `enum` descreve bem "um de vários erros possíveis". Para o `?` converter erros de outros tipos no seu, o seu tipo precisa implementar o trait `From<OutroErro>`. Esse é o mecanismo, e vale ler sobre ele no Book (cap. 9).

### 5. Módulos
O crate já tem `status.rs` e `tamagotchi.rs`. Um módulo novo é um arquivo novo declarado no `lib.rs` com `mod`. O que fica `pub` forma a "cara" do crate para quem usa. Decida o que é público e por quê: menos superfície pública, menos coisas para quebrar depois.

### 6. O problema de design desta seção: que horas são, para quem?
Releia o seu `Status`: ele guarda `latest_update: Instant`. Agora responda antes de codar:

- O `Instant` é um contador do **seu** processo, sem ligação com o calendário. O que significaria o `Instant` da raposa dentro do programa da coelhinha?
- A mensagem de estado precisa dizer "valor X **neste horário**" (decisão do `IDEIAS.md`). Que tipo de horário faz sentido para dois aparelhos diferentes concordarem?
- O núcleo da seção 1 recebe `Instant`. Como a mensagem que chega com **o horário do outro** vira algo que o núcleo entende? Onde mora essa conversão: dentro do núcleo, ou na borda? Você pode mudar o núcleo, ou deixá-lo como está e converter na borda; cada caminho custa algo. Escolha, justifique em comentário e registre no `IDEIAS.md` se mudar uma decisão existente.

Mais duas coisas em que pensar sobre o formato:
- **Versão**: o que acontece quando, daqui a um mês, você acrescentar um campo e a raposa ainda tiver o firmware antigo? Como o receptor percebe que não entende a mensagem?
- **Desconfiança**: o que impede um `{"love": 250}` de chegar? Ou um carinho com `n = 4000000000`? O decodificador deve **recusar**, e não confiar.

Nota da pesquisa: o formato binário `postcard` tem fio estável, mas é *não autodescritivo*, e compatibilidade entre versões do seu esquema **é problema seu**, não do formato. Num enum, a posição da variante é o que vai no fio. Por isso a prática comum é um número de versão em toda mensagem.

---

## 🌍 No mundo real
APIs web como a do Stripe ou do GitHub carregam versão na URL ou num cabeçalho porque clientes antigos continuam rodando por anos. Aplicativos de mensagens fazem o mesmo no protocolo: o servidor precisa reconhecer "esta mensagem é de um cliente que ainda não conhece o campo novo". O seu casal de amuletos tem o mesmo problema em miniatura, e muito mais difícil de atualizar à força, já que cada firmware é gravado no cabo.

---

## 🛠️ Exercício
> **Sua tarefa** — faça você mesmo, NÃO peça para a IA fazer:
>
> No crate `tamagotchi/`, crie um módulo de mensagens com dois tipos que viajam entre os amuletos (estado e carinho), serialização em JSON e leitura segura. O enunciado completo está no arquivo abaixo.
>
> **Arquivo**: `exercises/02-mensagens.md`
>
> **Critérios de sucesso** — você terminou quando:
> - [ ] `cargo test` passa, incluindo os testes novos **que você escreveu**
> - [ ] Ida e volta (valor → texto → valor) devolve o mesmo valor, para estado e para carinho
> - [ ] Entradas ruins (JSON quebrado, versão desconhecida, pontos acima de 100) devolvem `Err` e **nunca** `panic`; nenhum `unwrap()` no código que lê dados de fora
> - [ ] Você consegue explicar por que a mensagem não carrega `Instant` e onde mora a conversão para o horário do núcleo
>
> **Travou?** → `professor:hint`
> **Pronto para revisão?** → `professor:review`
> **Terminou e entendeu?** → `professor:done`

---

## 🔗 Recursos recomendados
- [The Rust Book, cap. 9: tratamento de erros](https://doc.rust-lang.org/book/ch09-00-error-handling.html) — `Result`, `?` e erros próprios
- [The Rust Book, cap. 10.2: traits](https://doc.rust-lang.org/book/ch10-02-traits.html) e [apêndice C: traits deriváveis](https://doc.rust-lang.org/book/appendix-03-derivable-traits.html)
- [The Rust Book, cap. 7: módulos e pacotes](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html)
- [serde.rs](https://serde.rs) — visão geral e atributos (`#[serde(...)]`)
- [docs do `serde_json`](https://docs.rs/serde_json) — `to_string`, `from_str` e o tipo de erro
- [Especificação do formato do `postcard`](https://docs.rs/crate/postcard/1.0.8/source/spec/src/wire-format.md) — para a parte extra: o que é estável e o que fica por sua conta
