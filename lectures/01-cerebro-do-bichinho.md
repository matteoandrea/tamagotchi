# 📖 Seção 1: O cérebro do bichinho
**Estudo**: Amuleto Tamagotchi em Rust · **Nível**: Intermediário
**Gerada em**: 2026-11-28

---

## 🧠 Conceito

Esta seção não tem relógio, tela nem rede. É só a **lógica**: o que é um estado do bichinho, como ele decai com o tempo e o que o carinho faz. Tudo roda no PC, e o mesmo código vai para o firmware depois. Você já programa em outra linguagem, então o foco aqui é o que muda em Rust.

### 1. Instalar e o ciclo básico
Instale o Rust com o `rustup` (link nos recursos). Os três comandos que você vai usar o tempo todo:

```
cargo new --lib nome    # cria um projeto-biblioteca
cargo build             # compila (e mostra os erros do compilador)
cargo test              # roda os testes
```

O compilador do Rust é rígido, mas as mensagens de erro costumam dizer o que consertar. Leia-as com calma: elas fazem parte do ensino.

### 2. `struct` e `impl`: dados e comportamento
Uma `struct` agrupa campos, e um bloco `impl` dá métodos a ela. Exemplo sem relação com o seu exercício:

```rust
struct Lampada {
    brilho: u8,
}

impl Lampada {
    fn nova() -> Lampada {          // função associada, sem self (como um "construtor")
        Lampada { brilho: 0 }
    }
    fn brilho(&self) -> u8 {         // só lê
        self.brilho
    }
    fn acender(&mut self) {          // altera
        self.brilho = 100;
    }
}
```

Repare no `&self` e no `&mut self`. Eles levam ao ponto mais importante da seção.

### 3. Ownership e empréstimo: a ideia central do Rust
Três regras:
1. Todo valor tem **um dono** (uma variável).
2. Só pode haver **um dono por vez**.
3. Quando o dono sai de escopo, o valor é liberado. Não há coletor de lixo.

Atribuir ou passar um valor para uma função **move** a posse (para tipos simples como números, o valor é **copiado**; isso é o trait `Copy`):

```rust
let a = String::from("oi");
let b = a;          // a foi MOVIDA para b
// println!("{a}"); // erro: a não vale mais
```

Para só usar um valor sem tomar a posse, você o **empresta** com uma referência:

- `&x`: leitura. Pode haver **várias** ao mesmo tempo.
- `&mut x`: leitura e escrita. Só pode haver **uma**, e nenhuma `&` junto.

Pense num documento: muita gente pode **ler** ao mesmo tempo, mas só uma pessoa por vez pode **editar**, e ninguém lê enquanto alguém edita. O compilador confere isso em tempo de compilação, e por isso Rust dispensa o coletor de lixo e evita corridas de dados.

Dica da pesquisa que vale aqui: **use `.clone()` à vontade no começo** e só otimize quando entender o problema.

### 4. `enum`, `Option` e `Result`
Em Rust, um `enum` pode carregar dados e o `match` obriga você a tratar todos os casos. Ausência de valor é `Option<T>` (`Some` ou `None`), e operação que pode falhar é `Result<T, E>` (`Ok` ou `Err`). Não existe `null`. Nesta seção você vai precisar de pelo menos um `enum` e vai se perguntar quando algo pode ou não existir.

### 5. Testes embutidos
Testes ficam no mesmo arquivo, num módulo marcado:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lampada_comeca_apagada() {
        assert_eq!(Lampada::nova().brilho(), 0);
    }
}
```

`cargo test` encontra e roda todos os `#[test]`.

### 6. O problema de design desta seção: o tempo
O decaimento depende do **tempo decorrido**, mas você não quer esperar 6 horas para testar. E o amuleto vai dormir por longos períodos, então não pode haver um timer rodando, e sim "valor + horário da última mudança" (já decidido no `IDEIAS.md`).

Pense antes de codar:
- Quem **sabe que horas são**: o próprio bichinho ou quem o chama?
- Como um teste conseguiria "avançar 6 horas" instantaneamente?
- A documentação de `SystemTime` avisa que ele **não é monotônico** (o relógio de parede pode andar para trás). Para o amuleto, o que pesa mais: o horário real que sobrevive ao sono, ou um contador que nunca volta?

Não existe uma resposta única. Escolha, justifique e deixe escrito no seu código.

---

## 🌍 No mundo real
Jogos de celular com "vidas" que se recarregam com o tempo costumam guardar só o **horário em que a última vida foi gasta** e calcular quantas já voltaram quando você abre o app. Não há um timer rodando no seu bolso. É exatamente o padrão que o seu amuleto vai usar.

---

## 🛠️ Exercício
> **Sua tarefa** — faça você mesmo, NÃO peça para a IA fazer:
>
> Crie o "cérebro" do bichinho como uma biblioteca Rust testada, **sem dependências externas**. O enunciado completo, com as regras do `IDEIAS.md`, está no arquivo abaixo.
>
> **Arquivo**: `exercises/01-cerebro-do-bichinho.md`
>
> **Critérios de sucesso** — você terminou quando:
> - [ ] `cargo test` passa, com pelo menos 3 testes seus além dos que já existem (decaimento, limites 0 e 100 e carinho; o nível 1–5 é só visual e não faz parte da lógica)
> - [ ] Os testes **não esperam** tempo de verdade
> - [ ] Você consegue explicar em voz alta por que cada método usa `&self`, `&mut self` ou toma posse
>
> **Travou?** → `professor:hint`
> **Pronto para revisão?** → `professor:review`
> **Terminou e entendeu?** → `professor:done`

---

## 🔗 Recursos recomendados
- [Instalar Rust (rustup)](https://rustup.rs) — o instalador oficial e o `cargo`
- [The Rust Book, cap. 3: conceitos comuns](https://doc.rust-lang.org/book/ch03-00-common-programming-concepts.html) — variáveis, tipos, funções, controle de fluxo (leia só o que ainda não conhece)
- [The Rust Book, cap. 4: ownership](https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html) — o capítulo mais importante desta seção
- [The Rust Book, cap. 5: structs](https://doc.rust-lang.org/book/ch05-00-structs.html) e [cap. 6: enums](https://doc.rust-lang.org/book/ch06-00-enums.html)
- [The Rust Book, cap. 11: testes](https://doc.rust-lang.org/book/ch11-00-testing.html)
- [Rust By Example](https://doc.rust-lang.org/rust-by-example/) — alternativa mais direta se o Book parecer lento
- [`std::time::SystemTime`](https://doc.rust-lang.org/std/time/struct.SystemTime.html) — leia o aviso sobre não ser monotônico
