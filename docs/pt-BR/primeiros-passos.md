# Primeiros passos com a QF-HDL

*[English version](../en/getting-started.md)*

Este guia vai da instalação até uma síntese verificada e reprodutível em cerca de quinze minutos.
A referência normativa é o [manuscrito da especificação](../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md), que também tem [tradução em inglês](../spec/QF-HDL-v0.1-Research-Manuscript.md); este guia pode ser lido sozinho.

## 1. Instalar

```sh
git clone https://github.com/charlesmmorais/QF-HDL.git
cd QF-HDL
cargo install --path crates/qf-cli --locked   # instala o comando `qf`
qf --version
```

Binários prontos e instaladores do Studio acompanham cada [release no GitHub](https://github.com/charlesmmorais/QF-HDL/releases), com checksums SHA-256 e atestados de proveniência do build.

## 2. Checar um programa

Todo arquivo QF-HDL começa com `qfhdl 0.1;`. Qubits são **recursos lineares**: cada um precisa terminar a vida explicitamente.
Salve como `leak.qfhdl`:

```qfhdl
qfhdl 0.1;
module Leak() {
    qubit a;
    h a;
}
```

```console
$ qf check leak.qfhdl
error[E1005]: qubit `a` is never released
 --> leak.qfhdl:3:11
  |
3 |     qubit a;
  |           ^ allocated here
5 | }
  | - scope ends while it is still alive
  = help (not verified): add `discard a;` before the end of the scope
```

Todo diagnóstico tem um código. `qf explain E1005` mostra a explicação; `qf explain` lista o catálogo completo.
As sugestões dizem se foram verificadas.

## 3. Simular

```console
$ qf run examples/ghz.qfhdl --args 3 --shots 1000
outcome result[0] result[1] result[2]  1000 shots, seed 85961500
  000      500  ████████████████████                      exact 0.500000
  111      500  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

A coluna **exact** vem da enumeração de todos os ramos de medição; não é estimativa.
As contagens são amostradas com semente fixa: repetir dá o mesmo resultado, e `--seed` muda a semente.
`--args 3` instancia o módulo genérico `GHZ<const N: uint>`.

`qf circuit ARQUIVO` mostra o circuito elaborado: laços desenrolados, chamadas expandidas e realimentação clássica mantida como `if`.

Módulos se compõem. Um módulo que declara resultado é chamado com `let`, e um módulo genérico é instanciado no ponto de chamada: `let far = Teleport(msg);`, `Spread<3>(q);`.
Um argumento `in` é consumido pela chamada, e o qubit devolvido pertence ao chamador, que deve liberá-lo.
`examples/teleport-relay.qfhdl` encadeia dois teleportes; execute-o com `qf run examples/teleport-relay.qfhdl --module Relay`.

## 4. Descrever o hardware e o contrato

Um `fabric` declara o que o alvo oferece; um `deploy` diz o que você exige:

```qfhdl
fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;  connect 1 <-> 2;  connect 2 <-> 3;
    switchable 0 <-> 3 initially off;     // acoplador que o compilador pode ligar
    native { h, x, z, cx, measure, reset };
    duration cx = 100ns;  duration measure = 800ns;  duration configure = 300ns;
    duration h = 50ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;                       // `ctrl` é um rótulo exportado com @port(ctrl)
    place target at 3;
    require latency <= 2us;                // restrição obrigatória: todo plano aceito a cumpre
    prefer minimize two_qubit_gates;       // objetivos, em ordem lexicográfica
    prefer minimize latency;
}
```

Métricas de contrato: `qubits`, `latency`, `two_qubit_gates`, `depth`, `risk`, `preserve_layout`, `gates`, `swaps`.
Se a malha não declara alguma duração, `latency` não pode ser calculada, e `require latency …` é relatado como **inconclusivo** (W4002), nunca presumido verdadeiro.

## 5. Sintetizar e verificar

```console
$ qf build examples/bell-adaptive.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: …)
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 9   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)
```

Como ler:

- **Rótulo de qualidade.** `optimal` sempre vem com o *escopo*, isto é, o limite inferior que o prova. Os outros rótulos são `best_found`, `inconclusive`, `proven_infeasible` e `no_plan_found`. Uma heurística que não encontra plano nunca é apresentada como prova de inviabilidade.
- **Verificador.** Um componente separado reconfere o plano escolhido: mapas, portas nativas, conectividade, posicionamento, contagens, tempo, requisitos e equivalência com o programa lógico.
- **QFC.** O `qf build` grava `bell-adaptive.qfc`, um registro em JSON canônico do plano, selado com SHA-256.

Reproduza em qualquer máquina:

```console
$ qf verify examples/bell-adaptive.qfc --source examples/bell-adaptive.qfhdl
reproduced: byte-identical QFC regenerated from the source
```

## 6. OpenQASM 3

```sh
qf export examples/ghz.qfhdl --args 3              # circuito lógico
qf export examples/bell-adaptive.qfhdl --physical  # plano físico sintetizado
qf export examples/bell-adaptive.qfhdl --physical --require-verified  # só se o verificador o provou
qf import programa.qasm -o programa.qfhdl          # OpenQASM 3 ou 2 → QF-HDL
```

As traduções relatam explicitamente o que não tem equivalente exato.
Por exemplo, `discard` não tem instrução em OpenQASM.

## 7. QF Studio

```sh
cd studio && pnpm install && pnpm tauri dev
```

O Studio usa o mesmo motor da CLI. Ele mostra a malha (arraste um qubit para reescrever a regra `place`), todos os candidatos da síntese e por que o vencedor venceu, o escalonamento, o circuito lógico × físico, o estado quântico, as estatísticas de medição e as evidências.
**F1** abre o modo Aprender (7 exercícios corrigidos) e **Ctrl+K** abre a paleta de comandos.
A interface está em português e inglês.

## 8. Editores e agentes de IA

- **Editores.** `qf lsp` é um servidor de linguagem (Language Server Protocol). Configure o editor para iniciá-lo em arquivos `*.qfhdl`.
- **Agentes de IA.** `qf mcp` é um servidor do Model Context Protocol via stdio, por exemplo `claude mcp add qfhdl -- qf mcp`. As nove ferramentas (`qfhdl_check`, `qfhdl_run`, `qfhdl_build`, …) são somente leitura e recebem texto-fonte, nunca caminhos de arquivo. O compilador continua sendo a autoridade: o agente recebe os mesmos diagnósticos e evidências que você.

## Próximos passos

- Siga o [tutorial](../tutorial/pt-BR/README.md), onze lições testadas, do primeiro qubit ao projeto de arquitetura.
- Leia os [`examples/`](../../examples) comentados (teleportação, reset por realimentação, eco) e as malhas reutilizáveis em [`profiles/`](../../profiles).
- A especificação cobre o sistema de tipos (§6), os Contratos de Síntese (§7.2), o formato QFC (§7.3) e a gramática (§11).
