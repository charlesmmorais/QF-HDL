<div align="center">

<img src="studio/public/logo.svg" alt="" width="88" height="88">

# QF-HDL

**Uma linguagem de descrição de arquiteturas quânticas reconfiguráveis, com síntese orientada por intenção e verificada.**

[![CI](https://github.com/charlesmmorais/QF-HDL/actions/workflows/ci.yml/badge.svg)](https://github.com/charlesmmorais/QF-HDL/actions/workflows/ci.yml)
[![CodeQL](https://github.com/charlesmmorais/QF-HDL/actions/workflows/codeql.yml/badge.svg)](https://github.com/charlesmmorais/QF-HDL/actions/workflows/codeql.yml)
[![Licença: Apache-2.0](https://img.shields.io/badge/licen%C3%A7a-Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](rust-toolchain.toml)

[English](README.md) · [Primeiros passos](docs/pt-BR/primeiros-passos.md) · [Tutorial](docs/tutorial/pt-BR/README.md) · [Manual de referência](docs/manual/pt-BR/README.md) · [Especificação (manuscrito)](docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md) ([tradução em inglês](docs/spec/QF-HDL-v0.1-Research-Manuscript.md)) · [Histórico de mudanças](CHANGELOG.md)

</div>

---

> **Estado: protótipo de pesquisa.** A QF-HDL v0.1 é uma linguagem proposta, com uma implementação de referência experimental.
> Não é padrão ratificado, ainda não tem release estável e não foi executada em hardware quântico.
> Cada afirmação abaixo é coberta pela suíte de testes, nos limites declarados na [especificação](docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md) (Apêndice A.3).

## Por que QF-HDL

Linguagens de circuito pedem que você escreva *como* o programa executa: que qubit fica onde e que SWAPs levam uma interação até outra.
A QF-HDL separa três coisas:

| Entidade | Descreve |
|---|---|
| `module` | **O que** calcular: propriedade linear dos qubits e efeitos explícitos (unitário, medição, descarte, reconfiguração…). |
| `fabric` | **Onde** pode executar: sítios, acopladores fixos e *comutáveis*, portas nativas, durações e taxas de erro. |
| `deploy` | **Que garantias** são exigidas: um *Contrato de Síntese* com restrições obrigatórias (`require`) e objetivos ordenados (`prefer`). |

O compilador compara todas as estratégias legais (porta direta, SWAP, ponte, transferência limpa, reconfiguração de acoplador) e escolhe um plano.
Um **verificador independente** reconfere o plano escolhido. O resultado é selado num arquivo **QFC** reprodutível: JSON canônico da RFC 8785 mais SHA-256.

```console
$ qf build examples/bell-adaptive.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 9   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)
```

Aqui o compilador ligou o acoplador de longo alcance em vez de rotear por SWAPs.
Ele também diz *em que sentido* o plano é ótimo, em vez de alegar otimalidade global.
O programa completo está em [`examples/bell-adaptive.qfhdl`](examples/bell-adaptive.qfhdl).

## O que vem incluído

| Componente | Descrição |
|---|---|
| **CLI `qf`** | `check`, `circuit`, `run`, `build`, `verify`, `explain`, `oracle`, `import`, `export`. Todo comando tem saída `--json` versionada. |
| **Simulador** | Vetor de estado, matriz densidade, enumeração exata de ramos para medição no meio do circuito e realimentação, amostragem com semente. |
| **Síntese + verificação** | Busca exaustiva de posicionamentos (até 5 040 por política), objetivos lexicográficos com desempate determinístico, verificador independente que reconta cada métrica de contrato que pode e confere a equivalência numericamente (15 checagens), selagem e reprodução do QFC. Plano refutado nunca é exportado. |
| **OpenQASM 3** | Importação (3 e 2) e exportação de planos lógicos ou físicos, com relatório explícito do que não pôde ser traduzido. |
| **Servidor MCP** | `qf mcp`: 9 ferramentas somente leitura para agentes de IA (recebem código, devolvem resultados estruturados; sem acesso a arquivos ou shell). |
| **Servidor LSP** | `qf lsp`: diagnósticos com correções rápidas, hover, completação, ir para a definição. |
| **QF Studio** | Aplicativo desktop (Tauri 2) com modo Aprender para estudantes, em português e inglês. Veja [`studio/`](studio/README.md). |
| **Conformidade** | Teste diferencial do parser Rust contra o reconhecedor da gramática da própria especificação. Veja [`conformance/`](conformance/README.md). |

## Início rápido

```sh
# Requer Rust ≥ 1.85; o rustup usa a versão estável fixada em rust-toolchain.toml
cargo install --path crates/qf-cli --locked

qf check examples/teleport.qfhdl
qf run   examples/ghz.qfhdl --args 3 --shots 1000
qf build examples/bell-adaptive.qfhdl
qf explain E1005
```

QF Studio (Node ≥ 22 e pnpm):

```sh
cd studio
pnpm install
pnpm tauri dev
```

Para usar a QF-HDL a partir de um agente de IA, registre `qf mcp` como servidor MCP via stdio, por exemplo `claude mcp add qfhdl -- qf mcp`.

Passo a passo completo: **[docs/pt-BR/primeiros-passos.md](docs/pt-BR/primeiros-passos.md)**.

## Ensino e pesquisa

- **[Tutorial: do zero à arquitetura verificada](docs/tutorial/pt-BR/README.md)**, em português e inglês. Onze lições, do primeiro qubit à comparação de malhas e à leitura das evidências de compilação. Todos os comandos são executados pela suíte de testes, que confere a saída impressa.
- **[Manual de referência](docs/manual/pt-BR/README.md)**, em português e inglês: sintaxe, semântica, regras, limites e diagnósticos de cada construção, a referência da linha de comando e o apêndice de diagnósticos. Os exemplos, os textos de ajuda, os excertos da gramática e a lista de diagnósticos são conferidos com as ferramentas pela suíte de testes.
- **Modo Aprender** do QF Studio: sete exercícios corrigidos automaticamente. Um teste prova que cada solução de referência passa e que nenhum enunciado inicial já vem resolvido.
- **Reprodutibilidade.** As execuções usam semente, o QFC é reproduzido byte a byte e todo resultado JSON identifica o esquema e a versão da ferramenta.
- **Afirmações honestas.** Os planos são rotulados `optimal` (com o escopo da prova), `best_found`, `inconclusive`, `proven_infeasible` ou `no_plan_found`. Dado ausente gera *inconclusivo* (W4002), nunca aprovação silenciosa.

Se usar a QF-HDL em trabalho acadêmico, cite-a. O botão **"Cite this repository"** do GitHub usa o [`CITATION.cff`](CITATION.cff).

## Contribuir

Contribuições em português ou inglês são bem-vindas. Leia o [CONTRIBUTING.md](CONTRIBUTING.md) e o [Código de Conduta](CODE_OF_CONDUCT.md).
Problemas de segurança devem ser relatados em privado, conforme o [SECURITY.md](SECURITY.md).

## Licença

[Apache License 2.0](LICENSE).
