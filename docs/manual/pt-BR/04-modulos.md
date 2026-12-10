# 4. Módulos, parâmetros e chamadas

[Índice](README.md) · Anterior: [Tipos e expressões](03-tipos-e-expressoes.md) · Próximo: [Blocos unitários e adjunto](05-unitarios-e-adjunto.md)

Um módulo é a unidade de computação da QF-HDL: aloca qubits, aplica operações, mede, decide com base em resultados clássicos e devolve um resultado. Módulos se compõem por chamadas, que a elaboração expande no lugar (*inlining*).

## Sintaxe

```ebnf
module      = "module" , id , [ generic ] , "(" , [ params ] , ")" ,
              [ "->" , type ] , block ;
generic     = "<" , const_param , { "," , const_param } , ">" ;
const_param = "const" , id , ":" , "uint" ;
params      = param , { "," , param } ;
param       = [ "in" | "inout" ] , type , id ;
block       = "{" , { stmt } , "}" ;
```

```ebnf
qdecl       = "qubit" , var , { "," , var } , ";" ;
var         = id , [ "[" , expr , "]" ] , [ "@" , "port" , "(" , id , ")" ] ;
```

```ebnf
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
call        = [ "adjoint" ] , call_expr , ";" ;
call_expr   = id , [ generic_args ] , "(" , [ operands ] , ")" ;
generic_arg = integer | id ;
generic_args = "<" , generic_arg , { "," , generic_arg } , ">" ;
ret         = "return" , operand , ";" ;
operands    = operand , { "," , operand } ;
operand     = indexed_id | "[" , operands , "]" ;
indexed_id  = id , [ "[" , expr , "]" ] ;
```

## Semântica

### Alocação e rótulos de porta

`qubit a, b[3];` aloca um qubit `a` e um vetor `b` de três qubits, todos no estado |0⟩. Cada qubit alocado pertence ao bloco que o declarou e precisa ser liberado com `discard` ou transferido com `return` antes do fim desse bloco ([capítulo 8](08-propriedade-linear-e-efeitos.md)).

`@port(rótulo)` exporta uma identidade estável do qubit para as implantações: a diretiva `place` refere-se ao rótulo, nunca ao nome local, que pode mudar sem quebrar a implantação. Num vetor, os elementos são `rótulo[0]`, `rótulo[1]`, …. Os rótulos são únicos por módulo. Um rótulo não torna o qubit público durante a execução e não o clona.

### Parâmetros

| Modo | Tipo | Significado |
|---|---|---|
| `inout` (padrão para qubits) | `qubit`, `qubit[N]` | Acesso exclusivo durante a chamada; o qubit volta ao chamador. O módulo chamado não pode encerrá-lo. |
| `in` | `qubit`, `qubit[N]` | Transferência de propriedade: o módulo chamado precisa liberá-lo (`discard`) ou devolvê-lo (`return`). Depois da chamada, o nome do chamador deixa de existir. |
| — | `bit`, `bit[N]` | Resultado de medição do chamador; o argumento é um nome. |
| — | `uint`, `bool` | Constante de elaboração do chamador; o argumento é um nome. |

Parâmetros clássicos só existem em módulos chamados por outros módulos. Um módulo de nível superior, isto é, aquele que `qf run`, `qf circuit` ou uma implantação elaboram diretamente, não tem quem forneça esses valores: use um parâmetro genérico. Os parâmetros `qubit` de um módulo de nível superior são entradas fornecidas pelo ambiente; o simulador os inicia em |0⟩.

### Parâmetros genéricos

`module M<const N: uint, const K: uint>(…)` declara constantes de elaboração. Elas podem dimensionar vetores, parâmetros e o tipo do resultado, e limitar laços. No nível superior, são fornecidas por `--args` na linha de comando ou pelos argumentos da implantação (`deploy M<3> on …`). Numa chamada, são instanciadas explicitamente, na ordem de declaração: `M<3, 2>(q);` ou `M<N, 2>(q);`. Cada argumento é um literal inteiro ou o nome de uma constante do chamador. Não há inferência a partir do tamanho dos argumentos.

### Resultado e `return`

`-> bit`, `-> bit[N]`, `-> qubit` e `-> qubit[N]` declaram o resultado. `return` é a última instrução do corpo e devolve um nome, um elemento ou uma lista ordenada (`return [a, b];`), cujo tamanho precisa coincidir com o declarado. Devolver qubits transfere sua propriedade a quem chamou. Um módulo sem tipo de resultado não tem `return`. Não existe `return measure …`: meça, libere e então devolva o bit.

### Chamadas

`M(args);` chama um módulo como instrução; `let r = M(args);` chama um módulo com resultado e vincula o valor devolvido. A chamada é expandida no lugar durante a elaboração; o corpo chamado não enxerga os nomes do chamador, apenas os argumentos. Os qubits alocados pelo módulo chamado aparecem no circuito prefixados por seu nome, como `Fresh.a`.

- Um resultado `qubit` é uma nova referência pertencente ao escopo que o recebe: precisa ser liberado ou devolvido, mesmo quando o módulo devolve o próprio qubit recebido com `in`. Nesse caso, o nome antigo é consumido e só `r` designa o qubit.
- Chamar como instrução um módulo com resultado `qubit` perderia o qubit: é erro. Um resultado `bit` pode ser ignorado.
- `let r = M(…)` exige que `M` declare um resultado. Blocos `unitary` não devolvem valor; por isso `adjoint` não aparece em `let`.

## Regras e limites

- Recursão, direta ou indireta, é rejeitada: a expansão não terminaria.
- O número de argumentos e de argumentos genéricos é verificado.
- Os tamanhos dos argumentos quânticos precisam coincidir com os dos parâmetros, calculados com as constantes instanciadas.
- Um mesmo qubit não pode ser passado duas vezes na mesma chamada.
- Um vetor declarado tem no máximo 4 096 elementos.

## Diagnósticos

| Código | Quando |
|---|---|
| [E1001](17-diagnosticos.md#e1001--incompatible-uses-of-a-linear-qubit-reference) | Uso do nome do chamador depois de uma transferência `in`; `inout` encerrado pelo módulo chamado. |
| [E1002](17-diagnosticos.md#e1002--aliased-operands) | O mesmo qubit passado em dois argumentos. |
| [E1005](17-diagnosticos.md#e1005--qubit-never-released) | Parâmetro `in` nunca liberado; resultado `qubit` descartado por uma chamada usada como instrução. |
| [E1007](17-diagnosticos.md#e1007--recursive-call) | Chamada recursiva. |
| [E1009](17-diagnosticos.md#e1009--undefined-name) | Módulo ou bloco unitário inexistente. |
| [E1011](17-diagnosticos.md#e1011--invalid-return) | `return` fora da última posição, em módulo sem resultado ou de tamanho errado. |
| [E1012](17-diagnosticos.md#e1012--missing-return) | Módulo com resultado sem `return`. |
| [E1014](17-diagnosticos.md#e1014--type-mismatch) | Argumento de tamanho ou tipo errado; `let` de chamada sem resultado; resultado `uint` ou `bool`. |
| [E1015](17-diagnosticos.md#e1015--wrong-number-of-operands-or-parameters) | Número errado de argumentos ou de argumentos genéricos. |
| [E1017](17-diagnosticos.md#e1017--duplicate-port-label) | Rótulo `@port` repetido. |
| [E1018](17-diagnosticos.md#e1018--classical-parameter-outside-the-core) | Parâmetro clássico num módulo de nível superior. |

## Exemplo

Um módulo genérico com parâmetro `inout`, um módulo que devolve um qubit novo e outro que o recebe com `in`:

<!-- file: modules.qfhdl -->
```qfhdl
qfhdl 0.1;

module Entangle<const N: uint>(inout qubit[N] reg) {
    h reg[0];
    for i in 1..N { cx reg[0], reg[i]; }
}

module Fresh() -> qubit {
    qubit a;
    x a;
    return a;
}

module Close(in qubit q) -> bit {
    let b = measure q;
    discard q;
    return b;
}

module Main<const N: uint>() -> bit[N] {
    qubit data[N] @port(data);
    Entangle<N>(data);
    let m = measure data;
    discard data;
    let f = Fresh();
    let flag = Close(f);
    return m;
}
```

```console
$ qf circuit modules.qfhdl --module Main --args 3
h data[0];
cx data[0], data[1];
cx data[0], data[2];
m[0] = measure data[0];
m[1] = measure data[1];
m[2] = measure data[2];
discard data[0];
discard data[1];
discard data[2];
x Fresh.a;
b = measure Fresh.a;
discard Fresh.a;
effects: UAMD
$ qf run modules.qfhdl --module Main --args 3 --shots 200
outcome m[0] m[1] m[2]  200 shots, seed 85961500
  000      104  █████████████████████                     exact 0.500000
  111       96  ███████████████████                       exact 0.500000
note: ideal model: no noise, no timing
```

Três erros comuns: o qubit devolvido é ignorado, o módulo genérico é chamado sem instanciação e o nome transferido é reutilizado:

<!-- file: call-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Fresh() -> qubit {
    qubit a;
    return a;
}

module Close(in qubit q) {
    discard q;
}

module Entangle<const N: uint>(qubit[N] reg) {
    h reg[0];
}

module Main() {
    Fresh();
    qubit q[2];
    Entangle(q);
    Close(q[0]);
    x q[0];
    discard q[1];
}
```

```console fails
$ qf check call-errors.qfhdl
error[E1005]: the qubit returned by `Fresh` is never released
  --> call-errors.qfhdl:17:5
   |
17 |     Fresh();
   |     ^^^^^^^ result dropped here
   = note: bind it with `let` and close it with `discard` (or transfer it with `return`)
   = rule: §6.2 linear ownership; §11 call results
   = help (not verified): bind the result with `let`

error[E1015]: `Entangle` takes 1 generic argument(s), found 0
  --> call-errors.qfhdl:19:5
   |
12 | module Entangle<const N: uint>(qubit[N] reg) {
   |        -------- declared here
19 |     Entangle(q);
   |     ^^^^^^^^ wrong number of generic arguments
   = note: instantiate it explicitly: `Entangle<N>(…)`
   = rule: §11 call

error[E1001]: use of qubit `q[0]` after it was transferred with `in`
  --> call-errors.qfhdl:21:7
   |
20 |     Close(q[0]);
   |     ------------ transferred with `in` here
21 |     x q[0];
   |       ^^^^ used here
   = note: qubit references are linear: after discard, transfer or return the capability no longer exists
   = rule: §6.2 linear ownership

failed: 3 error(s), 0 warning(s); 4 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Propriedade linear e efeitos](08-propriedade-linear-e-efeitos.md) para as regras de liberação.
- Tutorial, [Lição 5 — Unitários e genéricos](../../tutorial/pt-BR/05-unitarios-e-genericos.md) e [Lição 6 — Teleporte](../../tutorial/pt-BR/06-teleporte.md).

## Especificação

- Manuscrito, [§5.5 Parametrização](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#55-parametrização).
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): decisões normativas da revisão 4 (f) e da revisão 6 (a)–(e) sobre chamadas, resultados e instanciação genérica.
- Manuscrito, [§7.2 Contrato de Síntese](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#72-contrato-de-síntese-synthesis-contract) para `@port` e `place`.
