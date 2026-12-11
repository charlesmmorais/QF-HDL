# 1. Estrutura léxica

[Índice](README.md) · Próximo: [Arquivos e versão](02-arquivos-e-versao.md)

Este capítulo define como o texto de um arquivo QF-HDL é dividido em lexemas: identificadores, palavras reservadas, números, literais de tempo, operadores e comentários.

## Sintaxe

```ebnf
id          = /[A-Za-z_][A-Za-z0-9_]*/ ;
name        = /[A-Za-z_][A-Za-z0-9_]*/ ;
integer     = /[0-9]+/ ;
decimal     = /[0-9]+\.[0-9]+/ ;
number      = /[0-9]+(?:\.[0-9]+)?/ ;
time_unit   = /(?:ns|us|ms|s)(?![A-Za-z0-9_])/ ;
```

```ebnf
time_lit    = number , time_unit ;
```

Lexemas entre barras são expressões regulares.

## Semântica

**Codificação e espaços.** O arquivo é texto UTF-8. Espaços, tabulações e quebras de linha separam lexemas e não têm outro significado. Fora de comentários, somente caracteres ASCII são aceitos.

**Comentários.** `//` inicia um comentário que vai até o fim da linha; `/*` inicia um comentário que termina no primeiro `*/`. Comentários de bloco não se aninham: em `/* a /* b */ c */`, o comentário termina depois de `b`. Comentários podem conter qualquer texto UTF-8.

**Identificadores.** Um identificador começa por letra ASCII ou `_` e continua com letras, dígitos ou `_`. Maiúsculas e minúsculas são distintas: `Bell` e `bell` são nomes diferentes.

**Palavras reservadas.** As palavras abaixo não podem ser usadas como identificadores. Os nomes de portas também são reservados, de modo que `h`, `x`, `s` e `t` não podem nomear variáveis.

| Grupo | Palavras |
|---|---|
| Declarações | `qfhdl` `module` `unitary` `fabric` `deploy` `const` `in` `inout` `port` |
| Tipos | `qubit` `bit` `uint` `bool` |
| Instruções | `let` `measure` `adjoint` `if` `else` `for` `parallel` `return` `discard` |
| Portas | `h` `x` `y` `z` `s` `t` `rx` `ry` `rz` `cx` `cz` `swap` `reset` |
| Malhas | `sites` `connect` `native` `switchable` `initially` `on` `off` `duration` `error` |
| Implantações | `place` `at` `require` `prefer` `minimize` |
| Constantes | `pi` `true` `false` |

Na declaração de uma malha, a regra `name` aceita nomes de capacidades que são palavras reservadas, como `duration cx = 100ns;` (capítulo [9](09-malhas.md)).

**Números.** Um inteiro é uma sequência de dígitos decimais; um decimal tem dígitos dos dois lados do ponto (`0.5`, nunca `.5` nem `5.`). Não há sinal, expoente, separador de milhares nem base diferente de 10: `-1` é o operador unário `-` aplicado a `1`. Um inteiro precisa caber em 64 bits com sinal.

**Literais de tempo.** Um número seguido imediatamente de `ns`, `us`, `ms` ou `s` é um literal de tempo; `us` denota microssegundos. O valor é convertido exatamente para um número inteiro de picossegundos: `1.5us` é 1 500 000 ps. Um valor que não corresponda a um número inteiro de picossegundos, como `0.0001ns`, é rejeitado. A unidade só é reconhecida se não for seguida de letra, dígito ou `_`: `5sites` não é um literal de tempo.

**Intervalos.** `1..N` é lido como `1`, `..`, `N`, nunca como um decimal.

**Operadores e pontuação.** `;` `,` `(` `)` `[` `]` `{` `}` `->` `<->` `..` `@` `:` `=` `==` `!=` `<=` `>=` `<` `>` `&&` `||` `+` `-` `*` `/` `!`. Vence sempre o operador mais longo: `<->` antes de `<=` e de `<`.

## Regras e limites

- Identificadores são ASCII; texto em outras línguas só aparece em comentários.
- Comentários de bloco precisam ser fechados.
- Um sufixo numérico diferente de `ns`, `us`, `ms` e `s` (por exemplo, `ps`) é rejeitado.
- Literais inteiros acima de 9 223 372 036 854 775 807 são rejeitados.

## Diagnósticos

| Código | Quando |
|---|---|
| [E0001](17-diagnosticos.md#e0001--syntax-error) | Palavra reservada usada como identificador, ou qualquer outra sequência fora da gramática. |
| [E0002](17-diagnosticos.md#e0002--unterminated-block-comment) | `/*` sem `*/`. |
| [E0003](17-diagnosticos.md#e0003--invalid-number) | Sufixo de unidade inválido, literal inteiro grande demais, tempo que não é número inteiro de picossegundos. |
| [E0004](17-diagnosticos.md#e0004--unexpected-character) | Caractere fora da gramática léxica, como letras acentuadas num identificador. |

## Exemplo

Um arquivo válido com os dois tipos de comentário, com acentos apenas dentro deles:

<!-- file: lexical.qfhdl -->
```qfhdl
qfhdl 0.1;

/* ψ, θ = π/4, 50 µs */
// Ação: rz(θ)
module Lexical() -> bit {
    qubit q_0;
    rz(pi / 4) q_0;
    let m = measure q_0;
    discard q_0;
    return m;
}
```

```console
$ qf check lexical.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Uma palavra reservada no lugar de um identificador e um sufixo de unidade inexistente:

<!-- file: reserved.qfhdl -->
```qfhdl
qfhdl 0.1;

module Reserved() -> bit {
    let t = 1ps;
    qubit q;
    let m = measure q;
    discard q;
    return m;
}
```

```console fails
$ qf check reserved.qfhdl
error[E0001]: expected an identifier, found keyword `t`
 --> reserved.qfhdl:4:9
  |
4 |     let t = 1ps;
  |         ^ expected an identifier
  = note: `t` is a reserved word and cannot be used as an identifier
  = rule: §11 grammar

error[E0003]: invalid suffix `ps` on number
 --> reserved.qfhdl:4:14
  |
4 |     let t = 1ps;
  |              ^^ expected a time unit: ns, us, ms or s
  = rule: §11 time_lit

failed: 2 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Arquivos e versão](02-arquivos-e-versao.md) para a estrutura de um arquivo completo.
- [Tipos e expressões](03-tipos-e-expressoes.md) para o uso de números, ângulos e tempos em expressões.

## Especificação

- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): regras léxicas e decisão normativa (c) sobre nomes de portas reservados e (b) sobre tempos em picossegundos.
