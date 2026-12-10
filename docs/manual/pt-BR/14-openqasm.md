# 14. Importação e exportação OpenQASM

[Índice](README.md) · Anterior: [Malhas](09-malhas.md) · Próximo: [CLI](16-cli.md)

`qf import` traduz programas OpenQASM 3.0 ou 2.0 para a QF-HDL; `qf export` traduz um módulo QF-HDL para OpenQASM 3.0. A tradução nunca falha em silêncio: o que não tem equivalente é registrado num relatório ou rejeitado com a linha e uma sugestão.

## Relatório de tradução

Cada tradução produz um relatório, impresso depois do texto traduzido (ou sozinho, com `--output`), com entradas de dois níveis:

| Nível | Significado |
|---|---|
| `info` | O significado foi preservado; a entrada explica uma mudança de forma, como uma decomposição exata a menos de fase global. |
| `loss` | Algo foi omitido ou mudou de significado; a entrada diz o quê e por quê. |

Uma construção que não pode ser traduzida fielmente encerra o comando com um erro (código de saída 1), que indica a linha e a coluna e, quando possível, uma dica.

## Importação

**Aceito.** Declarações de registradores (`qubit`/`bit` e `qreg`/`creg`); portas de `stdgates.inc` e `qelib1.inc` e as primitivas `U` e `CX` do OpenQASM 2; definições `gate` do usuário, expandidas; o modificador `inv @`; difusão sobre registradores; `measure` nas duas sintaxes (`c = measure q;` e `measure q -> c;`); `reset`; `barrier`; `gphase`; `if`/`else` sobre bits clássicos.

**Portas padrão.** `id`, `i`, `h`, `x`, `y`, `z`, `s`, `sdg`, `t`, `tdg`, `sx`, `sxdg`, `rx`, `ry`, `rz`, `p`, `phase`, `u1`, `u2`, `u3`, `u`, `U`, `cx`, `CX`, `cnot`, `cy`, `cz`, `ch`, `swap`, `crx`, `cry`, `crz`, `cp`, `cphase`, `cu1`, `rzz`, `ccx`, `toffoli`, `cswap`, `fredkin`. As que não pertencem ao núcleo são realizadas por portas do núcleo; `p`, `phase`, `u1`, `u2`, `u3`, `u`, `U`, `sx`, `sxdg`, `cp`, `cphase` e `cu1`, assim como `sdg` e `tdg` escritas como `rz`, são idênticas a menos de fase global, e o relatório o declara.

**Rejeitado, com a linha e uma dica.** Sub-rotinas (`def`, `return`), calibrações de pulso (`defcal`, `cal`), portas opacas, laços (`for`, `while`, `break`, `continue`), `switch`, funções `extern`, aliases (`let`), computação clássica (`const`, `int`, `uint`, `float`, `angle`, `bool`, `complex`, `array`), temporização (`duration`, `stretch`, `delay`, `box`), entradas de execução (`input`) e outros modificadores.

**Descartado com registro.** `barrier` não tem semântica na QF-HDL, que escalona por dependência de dados.

**Resultado.** Um módulo sem parâmetros cujo resultado, quando o programa declara bits, é o vetor de todos os bits clássicos; cada qubit é liberado no fim. O nome do módulo vem de `--module` ou do nome do arquivo em *PascalCase* (`bell_pair.qasm` gera `BellPair`; um nome que começaria por dígito recebe o prefixo `M`).

**Limites.** Registradores de até 65 536 elementos; definições `gate` aninhadas até 64 níveis.

## Exportação lógica

`qf export arquivo.qfhdl [--module M] [--args …]` elabora o módulo e o escreve em OpenQASM 3.0 com `stdgates.inc`. Os qubits formam um registrador `q` e os bits um registrador `c`; comentários no início relacionam cada índice ao nome QF-HDL e ao rótulo `@port`.

| QF-HDL | OpenQASM 3 | Relatório |
|---|---|---|
| portas do núcleo, `sdg`, `tdg` | a mesma porta de `stdgates.inc` | — |
| `measure` | `c[i] = measure q[j];` | — |
| `reset` | `reset q[j];` | — |
| `if` de execução | `if (…) { … } else { … }` | — |
| `discard` | comentário `// discard q[j]` | `info`: não há instrução equivalente; o qubit fica ocioso. |
| alocação em \|0⟩ | declaração `qubit[n] q;` | `info`: o OpenQASM 3 deixa o estado inicial à implementação; `--reset` emite `reset q;` e o torna explícito. |
| parâmetro `qubit` do módulo | qubit do programa | `loss`: no OpenQASM, a entrada fornecida pelo chamador passa a começar no estado inicial da implementação. |

A exportação física, de um plano sintetizado sobre os sítios de uma malha (`--deploy`, `--physical`), é descrita no capítulo de implantações (em preparação).

## Diagnósticos

A importação e a exportação usam o relatório e os erros de tradução descritos acima, não o catálogo de diagnósticos. A exportação lógica elabora o módulo antes de traduzi-lo; um módulo com erros é rejeitado com os diagnósticos do [capítulo 17](17-diagnosticos.md).

## Exemplo

Importação de um programa OpenQASM 3 com uma porta realizada a menos de fase global e uma barreira:

<!-- file: bell_pair.qasm -->
```qasm
OPENQASM 3.0;
include "stdgates.inc";
qubit[2] q;
bit[2] c;
h q[0];
cx q[0], q[1];
p(pi/4) q[1];
barrier q;
c = measure q;
if (c[0]) x q[1];
```

```console
$ qf import bell_pair.qasm --output bell_pair.qfhdl
info: line 7: `p` realized with QF-HDL core gates (identical up to global phase)
info: line 8: `barrier` dropped: QF-HDL schedules from data dependencies; a barrier carries no semantics
$ qf check bell_pair.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
$ qf run bell_pair.qfhdl --shots 100
outcome c0 c1  100 shots, seed 85961500
  00       49  ████████████████████                      exact 0.500000
  11       51  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Laços ficam fora do núcleo e são rejeitados:

<!-- file: loop.qasm -->
```qasm
OPENQASM 3.0;
include "stdgates.inc";
qubit q;
for int i in [0:3] { x q; }
```

```console fails
$ qf import loop.qasm
error: 4:1: `for`: loops are outside the QF-HDL core (hint: unroll or compute it before exporting, or keep this part in the host framework)
```

Exportação lógica de um módulo com entrada, adjunto, realimentação e descarte:

<!-- file: export.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Phase(qubit q) {
    s q;
    t q;
}

module Exported(qubit data) -> bit[2] {
    qubit a;
    h a;
    adjoint Phase(a);
    cx a, data;
    let m = measure [a, data];
    if m[0] { x data; }
    discard a;
    return m;
}
```

```console
$ qf export export.qfhdl --reset
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl [..] from `Exported`.
// q[0] = data [caller-provided]
// q[1] = a
qubit[2] q;
bit[2] c; // c[0] = m[0], c[1] = m[1]
reset q;
h q[1];
tdg q[1];
sdg q[1];
cx q[1], q[0];
c[0] = measure q[1];
c[1] = measure q[0];
if (c[0] == 1) {
    x q[0];
}
// discard q[1]
loss: `data` is provided by the caller in QF-HDL; in OpenQASM it is the program qubit q[0] and starts in the implementation's initial state
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
```

## Veja também

- [CLI](16-cli.md#qf-import) para todas as opções e as saídas JSON.

## Especificação

- Manuscrito, [§2.4 OpenQASM 3](../../../QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#24-openqasm-3--cross-et-al-2022-r04).
- Manuscrito, [§12.2 Backends e eficiência real](../../../QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#122-backends-e-eficiência-real).
