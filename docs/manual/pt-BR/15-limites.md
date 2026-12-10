# 15. Limites da implementação

[Índice](README.md) · Anterior: [OpenQASM](14-openqasm.md) · Próximo: [CLI](16-cli.md)

A implementação de referência impõe limites de recursos para que nenhuma entrada, por menor que seja, esgote tempo ou memória no verificador, no servidor de linguagem ou no servidor MCP. Um limite atingido nunca produz um resultado silenciosamente errado: produz um erro, ou um resultado declarado não exaustivo ou inconclusivo.

## Limites

### Linguagem e elaboração

| Recurso | Limite | Ao exceder |
|---|---|---|
| Elementos de um vetor (`qubit r[n]`, `bit[n]`) | 4 096 | Erro [E1010](17-diagnosticos.md#e1010--constant-expression-required). |
| Passos de elaboração: instruções, iterações de laço e operações emitidas, depois de desenrolar laços e expandir chamadas | 1 048 576 (2²⁰) | Erro [E1020](17-diagnosticos.md#e1020--elaboration-limit-exceeded); a elaboração para. |
| Sítios de uma malha | 1 a 4 096 | Erro [E2003](17-diagnosticos.md#e2003--invalid-fabric-declaration). |
| Tempos | picossegundos inteiros | Erro E2003 numa malha; um literal de tempo que não é um número inteiro de picossegundos torna desconhecida a restrição que o usa. |

### Síntese e verificação

| Recurso | Limite | Ao exceder |
|---|---|---|
| Posicionamentos iniciais por política | 5 040 | Posicionamentos heurísticos; a exploração é declarada não exaustiva ([capítulo 11](11-resultados-de-sintese.md)). |
| Conjunto de Pareto relatado | 32 candidatos | Os demais não são relatados. |
| Registro da verificação de equivalência | 20 qubits | Verificação `undecided`; veredito `inconclusive` ([capítulo 12](12-verificador.md)). |
| Ramos de medição na verificação de equivalência | 4 096 | Idem. |
| Tolerância da equivalência | 10⁻⁹ absoluta, FP64 | Uma diferença maior é `failed`. |

### Simulação (`qf run`)

| Recurso | Limite | Ao exceder |
|---|---|---|
| Memória dos estados simultâneos | 2 GiB: vetor de estado até 27 qubits; matriz densidade até 13 | Erro. |
| Disparos (`--shots`) | 10 000 000 | Erro. |
| Ramos de medição enumerados | 65 536, ou menos se a memória não comportar | Cada disparo é simulado separadamente (trajetórias). |

### Ferramentas

| Recurso | Limite | Ao exceder |
|---|---|---|
| Registro importado de OpenQASM | 65 536 elementos | Erro de importação. |
| Definições `gate` aninhadas na importação | 64 níveis | Erro de importação. |
| `qf oracle` | 1 a 8 qubits; 2 000 000 estados visitados | Erro. |
| Inteiros num QFC | ±(2⁵³ − 1) | O arquivo é rejeitado. |

## Diagnósticos

| Código | Quando |
|---|---|
| [E1010](17-diagnosticos.md#e1010--constant-expression-required) | Um vetor excede 4 096 elementos. |
| [E1020](17-diagnosticos.md#e1020--elaboration-limit-exceeded) | A elaboração excede 2²⁰ passos. |
| [E2003](17-diagnosticos.md#e2003--invalid-fabric-declaration) | `sites` fora de 1 a 4 096. |

Os demais limites são relatados como erros da ferramenta (`error: …`, código de saída 1) ou como resultados inconclusivos, não como diagnósticos do catálogo.

## Exemplo

Dois laços aninhados de 1 024 iterações excedem o limite de elaboração, embora a fonte tenha poucas linhas. O erro aponta onde o limite foi atingido:

<!-- file: limit.qfhdl -->
```qfhdl
qfhdl 0.1;

module Spin(inout qubit q) {
    for i in 0..1024 {
        for j in 0..1024 {
            x q;
        }
    }
}
```

```console fails
$ qf check limit.qfhdl
error[E1020]: elaboration exceeds its limit of 1048576 steps (statements, loop iterations and operations, after unrolling loops and inlining calls)
 --> limit.qfhdl:5:9
  |
5 |         for j in 0..1024 {
  |         ^^^^^^^^^^^^^^^^^^ the limit is reached here

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Os limites da simulação:

<!-- file: wide.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wide() -> bit {
    qubit r[28];
    h r[0];
    let m = measure r[0];
    discard r;
    return m;
}
```

```console fails
$ qf run wide.qfhdl
error: simulation: StateVector for 28 qubits needs 4294967296 bytes; budget is 2147483648 bytes
$ qf run wide.qfhdl --shots 20000000
error: simulation: invalid configuration: 20000000 shots exceed the budget of 10000000
```

## Veja também

- [Capítulo 12](12-verificador.md) para o efeito dos limites do verificador no veredito.

## Especificação

- Manuscrito, [§7.4 Adaptive Synthesis Engine e análise ciente de estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#74-adaptive-synthesis-engine-e-análise-ciente-de-estado): revisão 5, limites do verificador.
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): revisão 7, limite de elaboração.
- Manuscrito, [§12.2 Backends e eficiência real](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#122-backends-e-eficiência-real).
