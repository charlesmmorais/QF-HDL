# 9. Malhas (`fabric`)

[Índice](README.md) · Anterior: [Propriedade linear e efeitos](08-propriedade-linear-e-efeitos.md) · Próximo: [Implantações e Contratos de Síntese](10-implantacoes-e-contratos.md)

Uma malha descreve o hardware-alvo como um grafo G = (V, E): sítios, conexões fixas, acopladores comutáveis, capacidades nativas e, opcionalmente, durações e probabilidades de erro. Malhas não executam nada por si: são o alvo de implantações.

## Sintaxe

```ebnf
fabric      = "fabric" , id , "{" , { fabric_item } , "}" ;
fabric_item = "sites" , integer , ";"
            | "connect" , integer , "<->" , integer , ";"
            | "native" , "{" , names , "}" , ";"
            | "switchable" , integer , "<->" , integer ,
              "initially" , ("on" | "off") , ";"
            | "duration" , name , "=" , time_lit , ";"
            | "error" , name , "=" , number , ";" ;
names       = name , { "," , name } ;
```

## Semântica

| Item | Significado |
|---|---|
| `sites N;` | A malha tem os sítios 0, 1, …, N − 1. Obrigatório e único. |
| `connect a <-> b;` | Aresta fixa, não orientada, entre os sítios `a` e `b`: permite operações de dois qubits entre eles. |
| `switchable a <-> b initially on;` | Acoplador comutável entre `a` e `b`, ligado ou desligado no início. O sintetizador pode reconfigurá-lo; cada reconfiguração custa `duration configure`. |
| `native { … };` | Capacidades que a malha realiza diretamente. Pode aparecer mais de uma vez; os conjuntos se somam. |
| `duration c = t;` | Duração da capacidade `c`, ou de uma reconfiguração quando `c` é `configure`. |
| `error c = p;` | Probabilidade de erro da capacidade `c`, com 0 ≤ p < 1. |

**Capacidades.** Os nomes aceitos em `native`, `duration` e `error` são as portas do núcleo (`h`, `x`, `y`, `z`, `s`, `t`, `rx`, `ry`, `rz`, `cx`, `cz`, `swap`), `measure` e `reset`; `duration` aceita também `configure`. A capacidade `s` cobre `s` e `sdg`; `t` cobre `t` e `tdg`.

**Arestas.** Uma aresta é fixa (`connect`) ou comutável (`switchable`), nunca ambas, e é declarada uma vez; `0 <-> 1` e `1 <-> 0` são a mesma aresta. Uma aresta indica que a interação é possível, não que os qubits estejam emaranhados.

**Durações.** Os tempos são convertidos para picossegundos inteiros. As durações alimentam o escalonamento e a métrica de latência das implantações; uma malha sem durações ainda é válida.

**Probabilidades de erro.** `error` declara um dado da malha, não uma calibração medida. Não altera a simulação ideal (`qf run`). Alimenta a métrica `risk` do Contrato de Síntese ([capítulo 10](10-implantacoes-e-contratos.md#métricas)).

**Uso pelas implantações.** Numa implantação, toda operação do módulo precisa ter realização na malha: ser nativa ou decomposta pelo sintetizador em capacidades nativas; uma operação de dois qubits precisa, além disso, ocorrer entre sítios conectados, diretamente ou por roteamento. Os diagnósticos E2001 e E2002 são emitidos nessa etapa.

## Regras e limites

- `sites` está entre 1 e 4 096.
- Sítios citados existem; não há laços (`2 <-> 2`) nem arestas repetidas.
- Cada `duration c` e cada `error c` é declarado no máximo uma vez.
- Uma duração precisa ser um número inteiro de picossegundos.

## Diagnósticos

| Código | Quando |
|---|---|
| [E2001](17-diagnosticos.md#e2001--interaction-without-viable-realization) | Na síntese: operação sem realização na malha. |
| [E2002](17-diagnosticos.md#e2002--coupler-does-not-exist) | Na síntese: reconfiguração de acoplador inexistente. |
| [E2003](17-diagnosticos.md#e2003--invalid-fabric-declaration) | `sites` ausente, repetido ou fora do intervalo; sítio inexistente; laço; aresta repetida; capacidade desconhecida; `duration` ou `error` repetido ou inválido. |
| [W2004](17-diagnosticos.md#w2004--duplicate-capability) | Capacidade repetida em `native`. |
| [W2005](17-diagnosticos.md#w2005--value-for-a-non-native-capability) | `duration` ou `error` de capacidade que a malha não oferece. |
| [W2006](17-diagnosticos.md#w2006--untimed-reconfiguration) | Acopladores comutáveis e durações, mas sem `duration configure`. |

## Exemplo

A malha `AdaptiveLine` do manuscrito, com um acoplador comutável e durações ilustrativas, não medidas:

<!-- file: fabric.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
    error cx = 0.01;
}
```

```console
$ qf check fabric.qfhdl
ok: 0 error(s), 0 warning(s); 0 callable(s), 1 fabric(s), 0 deployment(s)
```

Avisos não impedem a verificação, mas apontam dados que não serão usados ou que faltam:

<!-- file: fabric-warnings.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Warned {
    sites 3;
    connect 0 <-> 1;
    switchable 1 <-> 2 initially on;
    native { h, cx, h, measure };
    duration cx = 100ns;
    duration swap = 300ns;
}
```

```console
$ qf check fabric-warnings.qfhdl
warning[W2006]: switchable couplers without `duration configure`
 --> fabric-warnings.qfhdl:3:8
  |
3 | fabric Warned {
  |        ^^^^^^ reconfiguration cannot be timed
  = note: latency contracts that use couplers will be inconclusive (W4002)

warning[W2004]: capability `h` is listed twice
 --> fabric-warnings.qfhdl:7:21
  |
7 |     native { h, cx, h, measure };
  |                     ^ duplicate

warning[W2005]: `swap` is not native to this fabric
 --> fabric-warnings.qfhdl:9:5
  |
9 |     duration swap = 300ns;
  |     ^^^^^^^^^^^^^^^^^^^^^^ the value is never used
  = note: add it to `native { … }` or remove this line

ok: 0 error(s), 3 warning(s); 0 callable(s), 1 fabric(s), 0 deployment(s)
```

Declarações inválidas:

<!-- file: fabric-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Broken {
    sites 3;
    connect 0 <-> 3;
    connect 1 <-> 1;
    connect 0 <-> 1;
    switchable 1 <-> 0 initially off;
    native { h, cnot };
    duration h = 0.0001ns;
    error h = 1.5;
}
```

```console fails
$ qf check fabric-errors.qfhdl
error[E2003]: site 3 does not exist (fabric has 3 sites)
 --> fabric-errors.qfhdl:5:19
  |
5 |     connect 0 <-> 3;
  |                   ^ valid sites are 0 to 2
  = rule: §7.1 fabric declaration

error[E2003]: an edge cannot connect a site to itself
 --> fabric-errors.qfhdl:6:5
  |
6 |     connect 1 <-> 1;
  |     ^^^^^^^^^^^^^^^^ self-loop
  = rule: §7.1 fabric declaration

error[E2003]: edge 0<->1 is declared more than once
 --> fabric-errors.qfhdl:8:5
  |
7 |     connect 0 <-> 1;
  |     ---------------- first declared here
8 |     switchable 1 <-> 0 initially off;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ duplicate edge
  = note: an edge is either static (`connect`) or `switchable`, once

error[E2003]: unknown capability `cnot`
 --> fabric-errors.qfhdl:9:17
  |
9 |     native { h, cnot };
  |                 ^^^^ not a core gate, `measure` or `reset`
  = note: known capabilities: h, x, y, z, s, t, rx, ry, rz, cx, cz, swap, measure, reset

error[E2003]: duration is not an integer number of picoseconds
  --> fabric-errors.qfhdl:10:18
   |
10 |     duration h = 0.0001ns;
   |                  ^^^^^^^^ too fine or too large
   = rule: §7.1 fabric declaration

error[E2003]: error probability must be in [0, 1), found `1.5`
  --> fabric-errors.qfhdl:11:15
   |
11 |     error h = 1.5;
   |               ^^^ out of range
   = rule: §7.1 fabric declaration

failed: 6 error(s), 0 warning(s); 0 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- Tutorial, [Lição 7 — Malhas](../../tutorial/pt-BR/07-malhas.md).

## Especificação

- Manuscrito, [§7.1 Malha dinâmica](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#71-malha-dinâmica).
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): decisões normativas (a) e (b) da revisão 4.
