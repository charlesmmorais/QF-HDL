# 3. Tipos e expressões

[Índice](README.md) · Anterior: [Arquivos e versão](02-arquivos-e-versao.md) · Próximo: [Módulos](04-modulos.md)

A QF-HDL distingue recursos quânticos lineares (`qubit`) de valores clássicos que podem ser copiados (`bit`, `uint`, `bool`, reais e tempos). Expressões clássicas são avaliadas na elaboração, quando dependem só de constantes, ou em tempo de execução, quando dependem de resultados de medição.

## Sintaxe

```ebnf
type        = ("qubit" | "bit" | "uint" | "bool") ,
              [ "[" , expr , "]" ] ;
```

```ebnf
expr        = disjunction ;
disjunction = conjunction , { "||" , conjunction } ;
conjunction = comparison , { "&&" , comparison } ;
comparison  = additive , [ ("==" | "!=" | "<=" | ">=" | "<" | ">") , additive ] ;
additive    = product , { ("+" | "-") , product } ;
product     = unary , { ("*" | "/") , unary } ;
unary       = ("-" | "!") , unary | primary ;
primary     = time_lit | number | "pi" | "true" | "false" |
              indexed_id | "(" , expr , ")" ;
```

## Tipos

| Tipo | Valores | Onde aparece |
|---|---|---|
| `qubit`, `qubit[N]` | Referência linear a um qubit ou a um vetor de N qubits. Não tem valor clássico. | `qubit q;`, parâmetros, resultado de módulo. |
| `bit`, `bit[N]` | Resultado de medição na base Z (0 ou 1); um vetor é lido como inteiro sem sinal. | `let m = measure q;`, parâmetros, resultado de módulo. |
| `uint` | Inteiro não negativo, constante de elaboração. | Parâmetros genéricos `const N: uint`; parâmetros de módulos chamados. |
| `bool` | `true` ou `false`. | Condições; parâmetros de módulos chamados. |
| real | Número real de ponto flutuante (sem palavra-chave). | Ângulos de portas: `rz(pi / 4) q;`. |
| tempo | Inteiro de picossegundos (sem palavra-chave). | Literais `50ns`; durações de malha; contratos. |

Reais e tempos não têm nome de tipo: surgem de literais e de expressões e não podem ser declarados como parâmetros.

**Vetores.** Um vetor de qubits é declarado com o tamanho depois do nome, `qubit q[3];`, e um parâmetro com o tamanho no tipo, `qubit[3] q`. O tamanho é uma expressão constante maior ou igual a 1. Índices começam em 0, são constantes e são verificados na elaboração.

**Vetores de bits como inteiros.** Numa expressão, uma referência `m` a um `bit[N]` é lida como inteiro sem sinal *little-endian*: o elemento 0 é o bit menos significativo. Assim, `m == 2` testa `m[1] = 1` e `m[0] = 0`. Um elemento `m[i]` é um bit, utilizável diretamente como condição.

## Expressões

**Precedência**, da mais forte para a mais fraca: primários e parênteses; unários `-` e `!`; `*` e `/`; `+` e `-`; comparações; `&&`; `||`. Os operadores binários associam à esquerda. As comparações não se encadeiam: `a < b < c` é erro, escreva `a < b && b < c`. `&&` e `||` são de curto-circuito.

**Constantes de elaboração.** Uma expressão que só usa literais, `pi`, `true`, `false`, constantes genéricas, variáveis de laço e vínculos `let` constantes é calculada durante a elaboração. Tamanhos, índices, limites de laço, argumentos genéricos e parâmetros de portas precisam ser constantes.

| Operação | Operandos | Resultado |
|---|---|---|
| `+` `-` `*` | inteiros | inteiro; transbordamento de 64 bits é erro |
| `/` | inteiros | inteiro se a divisão é exata (`6 / 2` é `3`), real caso contrário (`7 / 2` é `3.5`) |
| `+` `-` `*` `/` | inteiro ou real | real |
| `+` `-` | tempos | tempo |
| `*` | tempo e inteiro não negativo | tempo |
| `/` | tempo e inteiro positivo | tempo, se a divisão é exata em picossegundos |
| comparações | dois números, dois tempos ou (`==`, `!=`) dois booleanos | `bool` |
| `&&` `\|\|` `!` | booleanos | `bool` |
| `-` unário | inteiro ou real | mesmo tipo |

Divisão por zero e transbordamento numa expressão constante são erros. Tempos não se comparam nem se combinam com números sem unidade.

**Valores em tempo de execução.** Uma expressão que menciona um resultado de medição é avaliada na execução. Em tempo de execução existem somente inteiros e booleanos: bits, vetores de bits lidos como inteiros, literais inteiros e booleanos. Combinar um real ou um tempo com um resultado de medição é erro. Expressões de execução servem a condições de `if` e a vínculos `let`; não servem a tamanhos, índices, limites de laço nem ângulos.

**Vínculos `let`.** `let nome = expr;` cria um vínculo imutável; não há atribuição. Um bloco interno pode declarar de novo um nome do bloco externo, ocultando-o até o fim do bloco; declarar o mesmo nome duas vezes no mesmo bloco é erro.

**Qubits não são valores.** Um qubit não pode aparecer numa expressão: meça-o primeiro (`let m = measure q;`).

## Diagnósticos

| Código | Quando |
|---|---|
| [E0001](17-diagnosticos.md#e0001--syntax-error) | Comparações encadeadas; expressão malformada. |
| [E0003](17-diagnosticos.md#e0003--invalid-number) | Literal inteiro fora do intervalo de 64 bits. |
| [E1008](17-diagnosticos.md#e1008--index-out-of-bounds) | Índice fora do tamanho declarado. |
| [E1009](17-diagnosticos.md#e1009--undefined-name) | Nome não declarado no escopo. |
| [E1010](17-diagnosticos.md#e1010--constant-expression-required) | Tamanho, índice, limite ou parâmetro que depende de medição; divisão por zero; transbordamento; vetor acima do limite de elaboração. |
| [E1013](17-diagnosticos.md#e1013--duplicate-declaration) | Nome declarado duas vezes no mesmo bloco. |
| [E1014](17-diagnosticos.md#e1014--type-mismatch) | Operador aplicado a tipos incompatíveis; qubit usado como valor; vetor de tamanho 0; real combinado com medição. |

## Exemplo

Constantes, ângulos e tempos na elaboração; um vetor de bits lido como inteiro na execução:

<!-- file: types.qfhdl -->
```qfhdl
qfhdl 0.1;

module Types<const N: uint>() -> bit {
    let theta = pi / N;
    let window = 2 * 50ns + 1.5us;
    qubit data[N], flag;
    x data[N - 1];
    rz(theta) data[0];
    let m = measure data;
    if m == 2 && m[0] == 0 { x flag; }
    let result = measure flag;
    discard data;
    discard flag;
    return result;
}
```

```console
$ qf circuit types.qfhdl --args 2
x data[1];
rz(1.570796) data[0];
m[0] = measure data[0];
m[1] = measure data[1];
if (([m[0], m[1]] == 2) && (m[0] == 0)) {
    x flag;
}
result = measure flag;
discard data[0];
discard data[1];
discard flag;
effects: UAMDC
$ qf run types.qfhdl --args 2 --shots 100
outcome result  100 shots, seed 85961500
  1      100  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

Tempos não se comparam com números sem unidade, e reais não existem em tempo de execução:

<!-- file: bad-types.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bad() -> bit {
    let limit = 10ns > 2;
    qubit q;
    let m = measure q;
    let half = m * 0.5;
    discard q;
    return m;
}
```

```console fails
$ qf check bad-types.qfhdl
error[E1014]: `>` is not defined for time and integer
 --> bad-types.qfhdl:4:17
  |
4 |     let limit = 10ns > 2;
  |                 ^^^^^^^^ type mismatch

error[E1014]: a real cannot be combined with measurement results
 --> bad-types.qfhdl:7:20
  |
7 |     let half = m * 0.5;
  |                    ^^^ only integers and booleans exist at run time
  = rule: §11 classical expressions

failed: 2 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Medição e controle](07-medicao-e-controle.md) para `measure` e `if`.
- Tutorial, [Lição 4 — Medição e realimentação](../../tutorial/pt-BR/04-medicao-e-realimentacao.md).

## Especificação

- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): precedência, decisões normativas (b) sobre tempos e (d) sobre vetores de bits.
- Manuscrito, [§6.1 Estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#61-estado): valores clássicos e capacidades quânticas.
