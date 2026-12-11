# 10. Implantações e Contratos de Síntese

[Índice](README.md) · Anterior: [Malhas](09-malhas.md) · Próximo: [Resultados de síntese](11-resultados-de-sintese.md)

Uma implantação (`deploy`) associa um módulo a uma malha e declara seu Contrato de Síntese: onde certos qubits começam (`place`), o que todo plano aceito deve satisfazer (`require`) e o que o compilador deve preferir entre os planos aceitos (`prefer minimize`). O contrato delimita o espaço de soluções; não prescreve cada operação de roteamento.

## Sintaxe

```ebnf
deploy      = "deploy" , id , [ generic_args ] , "on" , id , "{" , { rule } , "}" ;
rule        = "place" , indexed_id , "at" , integer , ";"
            | "require" , expr , ";"
            | "prefer" , "minimize" , id , ";" ;
```

## Semântica

**Alvo.** `deploy M on F { … }` sintetiza o módulo `M`, com os argumentos genéricos dados (`deploy GHZ<3> on F`), sobre a malha `F`; os dois são declarados no mesmo arquivo. O nome da implantação é `M@F`, usado por `qf build --deploy` e `qf export --deploy`. As regras podem vir em qualquer ordem; a ordem relativa dos `prefer` importa.

**`place rótulo at s;`** fixa o sítio inicial do qubit exportado com `@port(rótulo)`, no instante de sua alocação. Para um vetor, `place rótulo[i] at s;` fixa um elemento; o índice é uma constante. Nomes locais nunca são usados: renomear uma variável não quebra a implantação. `place` não fixa o sítio final; para exigir que cada qubit termine onde começou, use `require preserve_layout;`. Os qubits sem `place` têm o sítio inicial escolhido pelo sintetizador.

**`require e;`** declara uma restrição obrigatória. `e` é uma expressão booleana sobre as métricas abaixo, com literais, comparações, `!`, `&&` e `||`. Cada restrição é avaliada em lógica de três valores: verdadeira, falsa ou desconhecida. Um plano com uma restrição falsa é rejeitado. Um plano com uma restrição desconhecida não é rejeitado, mas o resultado é inconclusivo (W4002) e nunca é aceito como plano verificado para o contrato. `&&` é falso se um dos lados for falso, e `||` é verdadeiro se um dos lados for verdadeiro, mesmo que o outro seja desconhecido.

**`prefer minimize m;`** declara um objetivo. Os objetivos formam uma ordem lexicográfica: o primeiro decide; o segundo só desempata planos iguais no primeiro; e assim por diante. Depois dos objetivos do contrato, o desempate usa `two_qubit_gates`, `latency`, `depth`, `qubits` e `risk`, nessa ordem, omitindo os que o contrato já citou; persistindo o empate, vence o candidato de menor identificador. O resultado é, portanto, determinístico. Valores desconhecidos são ordenados por último.

### Métricas

| Métrica | Tipo | Definição |
|---|---|---|
| `qubits` | inteiro | Maior número de sítios que guardam estado ao mesmo tempo, auxiliares incluídos. |
| `latency` | tempo | Duração do caminho crítico do plano: preparação, operações, reconfigurações e medições. |
| `two_qubit_gates` | inteiro | Portas nativas de dois qubits, depois da decomposição. |
| `depth` | inteiro | Camadas de operações quânticas, com duração unitária para cada operação. |
| `risk` | real | Σ −ln(1 − eᵢ) sobre todas as operações do plano. |
| `preserve_layout` | booleano | Cada qubit termina no sítio em que começou. |
| `gates` | inteiro | Todas as portas nativas, depois da decomposição. |
| `swaps` | inteiro | SWAPs inseridos pelo roteamento. |

As contagens incluem as operações dos dois ramos de cada `if`. `gates` e `two_qubit_gates` contam portas; medições, `reset` e reconfigurações não são portas.

**`qubits`.** Um sítio guarda estado do primeiro uso (ou do início, se recebe um qubit no mapa inicial) até o último uso (ou até o fim, se termina com um qubit que não foi descartado). Reconfigurar um acoplador não é uso, e os sítios tocados dentro de um `if` são usados na posição do `if`. A medida é conservadora: um sítio conta entre dois usos mesmo que guarde |0⟩ nesse intervalo, como os sítios intermediários de um SWAP com restauração do mapa.

**`latency`.** Calculada pelo escalonamento com as `duration` da malha. Se falta a duração de alguma operação que o plano usa, o escalonamento usa passos unitários e `latency` é desconhecida.

**`risk`.** eᵢ é a probabilidade de erro declarada com `error` na malha para a capacidade da operação. Se alguma operação do plano não tem taxa declarada, `risk` é desconhecida: uma operação sem taxa não é considerada perfeita. As reconfigurações contam como operações da capacidade `configure`, para a qual `error` não pode ser declarado; por isso, `risk` é desconhecida em todo plano que reconfigura um acoplador. `risk` é uma métrica indireta sob a hipótese de erros independentes; não é uma estimativa de fidelidade, ignora correlações e não conta o tempo ocioso. Leia-a junto com `latency`.

**`swaps`.** Conta os SWAPs inseridos pelo roteamento, antes da decomposição nativa e da simplificação local. O compilador a conhece, mas o verificador independente não consegue recontá-la a partir do plano físico: `require swaps …` torna o veredito `inconclusive` ([capítulo 12](12-verificador.md)).

**Tipos nas comparações.** Uma métrica de tempo compara-se com um literal de tempo (`latency <= 2us`); uma métrica inteira, com um inteiro; `risk`, com um número. `preserve_layout` é a única métrica que pode aparecer sozinha num `require`.

## Regras e limites

- `M` é um módulo e `F` uma malha do arquivo.
- `place` só aceita rótulos exportados com `@port`, com índice constante e dentro dos limites para vetores; o sítio existe na malha; dois rótulos não ocupam o mesmo sítio e um rótulo não é posicionado duas vezes.
- `require` e `prefer` citam apenas as oito métricas; um `require` precisa ser booleano; `prefer minimize preserve_layout` não é permitido.
- Os sítios iniciais livres são enumerados exaustivamente até 5 040 posicionamentos por política de roteamento; acima disso, a busca é heurística e declarada não exaustiva ([capítulo 11](11-resultados-de-sintese.md)).
- `qf check` não sintetiza: confere o alvo da implantação (E4005), mas E4001, E4003, E4004, E4006, W4002, E2001 e os erros de tipo do contrato só aparecem em `qf build` e na exportação física.

## Diagnósticos

| Código | Quando |
|---|---|
| [E4005](17-diagnosticos.md#e4005--deploy-target-not-found) | O módulo ou a malha da implantação não existe. |
| [E4003](17-diagnosticos.md#e4003--invalid-placement) | `place` com rótulo não exportado, índice não constante, sítio inexistente, sítio ou rótulo repetido. |
| [E4004](17-diagnosticos.md#e4004--unknown-contract-metric) | Métrica desconhecida, ou métrica booleana em `prefer minimize`. |
| [E1014](17-diagnosticos.md#e1014--type-mismatch) | `require` sem comparação numa métrica não booleana, ou métrica indexada. |
| [E4001](17-diagnosticos.md#e4001--hard-constraint-violated) | Uma restrição é comprovadamente impossível. |
| [W4002](17-diagnosticos.md#w4002--hard-constraint-not-verifiable) | Uma restrição não pôde ser decidida no plano escolhido. |
| [E4006](17-diagnosticos.md#e4006--no-plan-found) | Nenhum plano do espaço explorado satisfaz as restrições. |
| [E2001](17-diagnosticos.md#e2001--interaction-without-viable-realization) | A malha não realiza alguma operação, ou não tem sítios suficientes. |

O significado de cada desfecho é descrito no [capítulo 11](11-resultados-de-sintese.md).

## Exemplo

Um par de Bell numa linha de três sítios, com os dois qubits nas pontas. A malha declara durações e taxas de erro para todas as operações que o plano usa, de modo que `latency` e `risk` são conhecidas:

<!-- file: deploy.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
    error measure = 0.02;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require risk <= 0.1;
    prefer minimize latency;
}
```

```console
$ qf build deploy.qfhdl --no-qfc
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    verified (15 independent checks)
```

O risco é −ln(1 − 0,001) + 3 · (−ln(1 − 0,01)) + 2 · (−ln(1 − 0,02)) ≈ 0,0716: uma `h`, três `cx` e duas medições.

Sem `error measure`, o risco passa a ser desconhecido, e o resultado, inconclusivo:

<!-- file: unknown-risk.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require risk <= 0.1;
    prefer minimize latency;
}
```

```console fails
$ qf build unknown-risk.qfhdl --no-qfc
warning[W4002]: `require risk <= 0.1` cannot be verified
  --> unknown-risk.qfhdl:30:5
   |
30 |     require risk <= 0.1;
   |     ^^^^^^^^^^^^^^^^^^^^ not verifiable
   = note: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)
   = note: the result is inconclusive and is not accepted as a verified plan for this contract
   = rule: §7.2 missing information makes the result inconclusive

Bell@Line  inconclusive — undecided: ["`risk <= 0.1`: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)"]
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ? risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    inconclusive (15 independent checks)
    ✘ require risk <= 0.1: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)
```

Erros de contrato são relatados juntos, antes de qualquer síntese:

<!-- file: contract-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, cx, measure };
}

deploy Bell on Line {
    place data at 1;
    place ctrl at 7;
    require depth;
    prefer minimize fidelity;
    prefer minimize preserve_layout;
}
```

```console fails
$ qf build contract-errors.qfhdl --no-qfc
error[E4003]: `Bell` has no exported port `data`
  --> contract-errors.qfhdl:21:11
   |
21 |     place data at 1;
   |           ^^^^ unknown port label
   = note: exported ports: ctrl, target
   = rule: §7.2 `place` accepts only labels exported with `@port`

error[E4003]: site 7 does not exist in `Line`
  --> contract-errors.qfhdl:22:19
   |
22 |     place ctrl at 7;
   |                   ^ valid sites are 0 to 2

error[E1014]: `require depth;` needs a comparison
  --> contract-errors.qfhdl:23:13
   |
23 |     require depth;
   |             ^^^^^ `depth` is not boolean
   = note: for example `require depth <= …;`

error[E4004]: unknown metric `fidelity`
  --> contract-errors.qfhdl:24:21
   |
24 |     prefer minimize fidelity;
   |                     ^^^^^^^^ not a contract metric
   = note: metrics: qubits, latency, two_qubit_gates, depth, risk, preserve_layout, gates, swaps
   = rule: §7.2 contract metrics

error[E4004]: `preserve_layout` is a boolean metric and cannot be minimized
  --> contract-errors.qfhdl:25:21
   |
25 |     prefer minimize preserve_layout;
   |                     ^^^^^^^^^^^^^^^ not an objective
   = note: state it as a hard constraint: `require preserve_layout;`

the program has 5 error(s)
```

Uma implantação de um módulo que não existe:

<!-- file: missing-module.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Line {
    sites 2;
    connect 0 <-> 1;
    native { h, cx, measure };
}

deploy Ghz on Line {}
```

```console fails
$ qf build missing-module.qfhdl --no-qfc
error[E4005]: module `Ghz` is not declared
 --> missing-module.qfhdl:9:8
  |
9 | deploy Ghz on Line {}
  |        ^^^ unknown module
  = rule: §7.2 a deployment instantiates a module of the file

the program has 1 error(s)
```

## Veja também

- Tutorial, [Lição 8 — Contratos de síntese](../../tutorial/pt-BR/08-contratos.md).
- [Capítulo 11](11-resultados-de-sintese.md): o que `qf build` responde e como ler o resultado.

## Especificação

- Manuscrito, [§7.2 Contrato de Síntese](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#72-contrato-de-síntese-synthesis-contract): revisões 4 e 7, métricas normativas e verificáveis.
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar).
