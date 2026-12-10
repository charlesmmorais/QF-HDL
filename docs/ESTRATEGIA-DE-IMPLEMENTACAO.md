# QF-HDL — Estratégia de implementação (proposta para discussão)

**Base:** `spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md` (rev. 3, 09/12/2026)
**Estado:** aprovada com ajustes em 09/12/2026; implementação em andamento.

### Decisões aprovadas

| # | Decisão |
|---|---|
| 1 | **Studio desktop** com Tauri 2: o motor Rust roda nativamente no processo do aplicativo (sem WASM, sem limite de ~20 qubits do navegador). |
| 2 | Interface em **PT-BR e EN**, com infraestrutura de i18n para novos idiomas (catálogos por locale, detecção, fallback). Código em inglês. Documentação em `docs/pt-BR` e `docs/en`, preparada para outros idiomas. |
| 3 | Primeira entrega: Fundação, Física, Linguagem, Síntese, CLI/MCP/LSP e Studio. Extensões depois. |
| 4 | **Somente uso local**; sem demo pública. |
| 5 | Lacunas da especificação entram **no próprio manuscrito** (revisão 4). |
| 6 | **Versão web preparada para o futuro** (não entregue agora). Ver §2.1. |
| 8 | **Público acadêmico:** o projeto deve servir a estudantes e professores e ter credibilidade para pesquisa. Ver §2.3. |
| 7 | **Interoperabilidade:** importação/exportação OpenQASM 3 (`qf-interop`) antecipada para a primeira entrega. Adaptadores Python (PyO3) para Qiskit e Cirq, importação de `Target`/`Device` como `fabric` e comparação com transpiladores externos ficam na fase de Extensões. Ver §2.2. |

### 2.3 Público acadêmico (decisão 8)

- **Estudantes:** Modo Aprender com exercícios verificados pelo motor; diagnósticos didáticos que explicam a física e citam o manuscrito; PT-BR/EN; gratuito e offline.
- **Professores:** trilhas de aula alinhadas aos Volumes I–III (§15.1 do manuscrito) e exemplos progressivos.
- **Pesquisa:** reprodutibilidade (seed, versões e hashes no QFC), `CITATION.cff` e DOI (Zenodo), comparações honestas com Qiskit/TKET pelo mesmo verificador, interoperabilidade OpenQASM 3.
- **Regra:** afirmar apenas o que foi provado ou medido.

### 2.2 Interoperabilidade sem perder identidade (decisão 7)

- A QF-HDL é a fonte da verdade: malha, Contrato de Síntese, linearidade e evidência não têm equivalente em OpenQASM.
- Exportação: a partir do plano verificado (físico) ou do módulo lógico; cada exportação acompanha um **relatório de perdas** (por exemplo, contrato vira comentário; reconfiguração de acoplador não exportável). Efeito não exprimível → **falha explícita**, nunca descarte silencioso (§2.4 do manuscrito).
- Importação: subconjunto documentado de OpenQASM 3 → `module`; o ciclo de vida dos qubits é inferido e os `discard` gerados vêm com aviso.
- Testes de ida e volta com equivalência conferida pelo `qf-verify`. Vocabulário: "interoperável", não "compatível".

### 2.1 Preparação para a versão web (decisão 6)

- **Núcleo portável:** `qf-syntax`, `qf-semantics`, `qf-ir`, `qf-fabric`, `qf-compile`, `qf-verify`, `qf-sim`, `qf-qfc` e `qf-api` não fazem I/O, não leem relógio do sistema e não criam threads diretamente. O paralelismo (`rayon`) fica atrás da feature `parallel`, ligada por padrão no nativo e desligada no `wasm32`. Os limites de tempo usam um relógio injetado.
- **Contrato único de API:** `qf-api` recebe e devolve JSON com schemas versionados. O mesmo contrato serve à CLI, ao MCP, ao Tauri e, no futuro, a um crate `qf-wasm` (`wasm-bindgen`).
- **Frontend agnóstico de transporte:** o Studio fala apenas com a interface `EngineClient`, que hoje tem a implementação `TauriEngine` (IPC) e, depois, ganhará `WasmEngine` (Web Worker). Arquivos passam por um `FileSystemPort` (diálogos nativos hoje, File System Access API no futuro). Nenhum componente importa `@tauri-apps/*` diretamente.
- **Garantia contínua:** a CI executa `cargo check --target wasm32-unknown-unknown --no-default-features` no núcleo e um build Vite "web" do frontend com um motor de stub, para a versão web não regredir.

---

## 1. Tese do produto

O manuscrito não pede "mais um simulador de circuitos". O diferencial é a **integração verificável**:

> *intenção (módulo) + alvo (malha) + Contrato de Síntese (deploy) → plano escolhido entre várias estratégias → evidência de por que ele é válido.*

Por isso, a implementação precisa tornar visíveis três coisas que nenhuma ferramenta mostra junto:

1. **O que o compilador decidiu** (SWAP, ponte, acoplador, transferência para ancilla limpa…).
2. **Por que decidiu** (ordem lexicográfica do contrato, alternativas descartadas, restrições).
3. **O que está e o que não está provado** (`verified` / `not_verified`, qualidade da solução: ótima comprovada, viável, inconclusiva, inviável comprovada).

Tudo o que construirmos serve a essas três coisas. A interface existe para tornar isso evidente e bonito, não para decorar.

## 2. Arquitetura

Um único motor em Rust, compilado para dois destinos. Isso cumpre a exigência do §12: "não há caminho de compilação menos rigoroso para IA".

```
                 ┌──────────────── qf-core (Rust, #![forbid(unsafe_code)]) ────────────────┐
 fonte .qfhdl →  │ syntax → semantics → IR SSA linear → ASE (síntese) → verify → sim/QFC  │
                 └────────────────────────────────────────────────────────────────────────┘
                     │ nativo                         │ nativo                │ nativo (IPC Tauri)
                 qf-cli (check/build/run/        qf-mcp (stdio)           QF Studio (desktop Tauri 2)
                 explain/verify/fmt)             qf-lsp (VS Code etc.)
```

### Workspace (segue o §12.1, com 3 crates a mais)

| Crate | Responsabilidade | Destaques técnicos |
|---|---|---|
| `qf-syntax` | lexer, parser, AST, spans | Parser descendente recursivo escrito à mão (melhores diagnósticos e recuperação de erro para o editor). Árvore sem perdas para `qf fmt`. |
| `qf-semantics` | nomes, elaboração, tipos, efeitos, linearidade | Elaboração de genéricos `const`, desdobramento de `for`, inferência de efeitos U/A/M/D/C/Q/R/O, verificador linear (E1001–E1004), restrições de `unitary`, derivação de `adjoint`. |
| `qf-ir` | SSA linear + verificador | Formato textual idêntico ao do §6.2, com ida e volta (parse ↔ print) testada. |
| `qf-fabric` | perfis, topologia versionada, transições | Sítios, arestas fixas, acopladores comutáveis com estado, portas nativas, durações, taxas de erro opcionais. Perfis "ideais" sempre rotulados. |
| `qf-compile` | lowering, **ASE**, posicionamento, roteamento, escalonamento | Ver §3. |
| `qf-verify` | verificador **independente** | Caminho de código separado do compilador. É o único lugar que constrói `VerifiedPlan` (construtor `pub(crate)`). |
| `qf-sim` | backends | Statevector (kernels por máscara de bits + `rayon`), trajetórias com semente (ChaCha), **matriz densidade** para n pequeno (reset e descarte corretos por traço parcial), canais de Kraus. |
| `qf-interop` | OpenQASM 3 | Exportação de subconjunto documentado; falha explícita quando um efeito não é exportável. |
| `qf-qfc` *(novo)* | artefato de configuração QFC | JSON + JCS (RFC 8785) + SHA-256, schema `qf.qfc.v1`, rejeição de NaN, infinito e chaves duplicadas. |
| `qf-mcp` | servidor MCP | `rmcp` fixado; stdio; ferramentas `qf_spec`, `qf_check`, `qf_compile`, `qf_simulate`, `qf_explain` (+ `qf_verify`); recursos `qf://…`; limites de qubits, shots, RAM e tempo. |
| `qf-lsp` *(novo)* | Language Server | Diagnósticos, hover com tipo e efeitos, autocompletar, ir-para-definição, semantic tokens, inlay hints de efeitos, quick fixes. |
| `qf-api` *(novo)* | API tipada única | Fachada usada por CLI, MCP, LSP e Studio; respostas com schemas versionados (`qf.check.v1`…). |
| `studio/src-tauri` | Studio desktop | Comandos Tauri que chamam `qf-api` diretamente. |
| `qf-cli` | CLI | `check`, `build`, `run`, `explain`, `verify`, `fmt`, `lsp`, `mcp`. |

`qf-protocol` e `qf-experiment` entram na Fase 6.

## 3. O coração: Adaptive Synthesis Engine (ASE)

O pipeline segue exatamente o §7.4, oito etapas:

1. **Elaborar** módulo e contrato (genéricos resolvidos, `place` validado → E4003).
2. **Fatos certificados**: análise abstrata conservadora {Zero, One, Base conhecida, Unknown} + independência. A junção de caminhos mantém só os fatos comuns. Na dúvida, o resultado é Unknown.
3. **Enumerar alternativas legais** para cada interação não adjacente:
   - porta direta;
   - cadeia de SWAP (mapa livre / restaurado);
   - **porta-ponte** sintetizada por BFS em GL(n,2), com cache;
   - **habilitação de acoplador** (efeito R, custo `configure`, versão de topologia incrementada);
   - **transferência para ancilla limpa** com 2 CX (exige o fato Zero no destino, com testemunha);
   - **preparação de Bell com auxiliares limpos** (só quando a região é reconhecida como preparação a partir de |0…0⟩);
   - heurística **SABRE** para instâncias grandes.
4. **Escalonar** por lista (ASAP) com reservas de sítios, acopladores e exclusividade, usando as durações do perfil e as dependências clássicas do feedback.
5. **Filtrar `require`**: Satisfeito / Violado (E4001) / **Inconclusivo (W4002)** quando faltam dados. Exemplo: `require latency` numa malha sem `duration` declarada fica inconclusivo.
6. **Ordenar por `prefer`** de forma lexicográfica exata, e montar a fronteira de Pareto para a interface.
7. **Verificar** no `qf-verify`: equivalência unitária a menos de fase global e permutação final; equivalência de instrumento, ramo a ramo, quando há medições; testemunhas de pré-condição.
8. **Emitir evidência**: alterações inseridas, mapas inicial e final, restrições satisfeitas, modelo de custo, nível de verificação e qualidade da solução.

**Oráculo exato:** a busca exaustiva reproduz o Apêndice A.2 e vira teste de regressão permanente.

| Caso | Esperado (manuscrito) |
|---|---|
| line3, CX(0,2): mapa livre / restaurado | 4 / 4 |
| line4, CX(0,3): mapa livre / restaurado | 7 / 8 |
| Bell em (0,2) com auxiliar limpo | 3 CX |
| Bell em (0,3) com auxiliares limpos | 5 CX em 3 camadas |
| Transferência para destino limpo | 2 CX, referência externa preservada |

**Demo-assinatura (§7.2):** `deploy Bell on AdaptiveLine` com `place ctrl at 0; place target at 3; require latency <= 2us`. O ASE lista as cinco estratégias da tabela do §7.1, verifica cada uma, escolhe o acoplador direto (1 CX) pela ordem lexicográfica e mostra que, invertendo a ordem dos `prefer`, a escolha muda e por quê.

## 4. QF Studio — a interface

**Stack:** Tauri 2 (desktop) + React 19 + TypeScript + Vite, Monaco Editor, motor Rust nativo chamado por IPC em threads de trabalho (a interface nunca trava), Zustand, i18next (PT-BR/EN, extensível), SVG/Canvas próprios para malha, Gantt, circuitos e esferas de Bloch. Projetos são arquivos `.qfhdl` locais, abertos e salvos pelo sistema.

### Painéis (todos sincronizados por um único cursor de tempo)

1. **Editor inteligente.** Diagnóstico a cada tecla vindo do motor real, não de uma imitação em JavaScript. Hover mostra tipo e efeitos; inlay hints com selos de efeito (`U` `M` `D` `R`…) em cada linha; quick fixes (por exemplo, inserir `discard q;`); code lens `▶ Simular · ⚙ Sintetizar · ? Explicar`.
2. **Malha viva.** Grafo interativo da malha: acopladores comutáveis tracejados que acendem quando habilitados, e as identidades dos qubits animadas percorrendo os SWAPs. Arrastar um qubit para um sítio **reescreve o `place` no código** (edição bidirecional código ↔ visual).
3. **Explorador de Estratégias (ASE).** Gráfico de Pareto (CX × latência × risco) com todas as alternativas, cada uma com selo de verificação. Ao clicar, aparece a explicação ("vencedora porque `two_qubit_gates` = 1 < 4; desempate…"). Um painel "e se…" reordena os `prefer` e reexecuta a síntese ao vivo.
4. **Linha do tempo (Gantt).** Uma faixa por sítio, operações coloridas por efeito, caminho crítico destacado e setas de espera clássica no feedback e na teleportação.
5. **Circuito lógico × físico, em modo diff.** As operações inseridas pelo compilador aparecem destacadas e cada uma é clicável para ver "de onde veio".
6. **Inspetor de estado.** Marcado como efeito `O`, observação exclusiva de simulador; o E3001 impede usá-lo em hardware físico. Mostra amplitudes com fase em roda de cores, Q-sphere e **esferas de Bloch dos estados reduzidos** (num estado emaranhado o vetor encolhe: o emaranhamento fica visível), matriz de entropia/concorrência entre pares e execução passo a passo.
7. **Medição com rigor estatístico.** Histograma observado × teórico com intervalos de Wilson e teste χ² pré-definido (§14.1: nunca comparar frequência por igualdade exata). **Demo do §8.1:** medir Bell só em Z não distingue emaranhamento de mistura clássica; medir em X/Y distingue, e a interface mostra os dois lado a lado.
8. **Painel de Evidências.** Listas `verified` e `not_verified`, qualidade da solução, hash QFC, download do artefato e o comando CLI/MCP equivalente a cada ação ("esta ação = `qf build --profile adaptive-line …`"). Isso demonstra a paridade exigida pelo §12.
9. **Modo Aprender.** Trilha guiada Bell → roteamento → feedback → adjoint → GHZ → teleportação, com links para as seções do manuscrito. Cada passo é um exercício verificado pelo motor.

Ainda no Studio: paleta de comandos (Ctrl+K), uso completo pelo teclado, tema escuro e claro, paleta acessível para daltonismo, respeito a `prefers-reduced-motion` e interface bilíngue PT-BR/EN.

## 5. Garantia de qualidade (o que sustenta o "100/100")

| Camada | Mecanismo |
|---|---|
| Física | Testes do §14.1 inteiros (HH, XX, Bell, GHZ, Reset em Bell → um qubit em \|0⟩ e outro em I/2 na matriz densidade, feedback, ancilla, teleportação nos 6 estados × 4 ramos + referência emaranhada). |
| Manuscrito | Scripts dos Apêndices A, A.1 e A.2 portados como testes Rust; resultados idênticos aos publicados. |
| Gramática | Conformidade com o Apêndice C (10 fragmentos, 3 positivos, 6 negativos) **e teste diferencial**: um gerador baseado na EBNF produz milhares de programas, e o parser Rust precisa concordar com o reconhecedor Python. |
| Propriedades | `proptest`: o verificador linear nunca aceita duplicação; adjoint(adjoint(U)) = U; o plano roteado é equivalente ao lógico. |
| Robustez | `cargo-fuzz` no parser e no elaborador. |
| Paridade | O mesmo programa por CLI, MCP e Studio gera o mesmo hash QFC. |
| Interface | Vitest + Playwright (fluxos E2E), auditoria de acessibilidade (axe), Lighthouse. |
| CI | GitHub Actions: fmt, clippy `-D warnings`, testes, cobertura (llvm-cov), `cargo-deny` (licenças), build do Studio, E2E. |

Regra de honestidade transversal: nenhuma saída diz mais do que foi provado. Perfis ideais são rotulados, estimativas são separadas de medidas e uma heurística nunca vira "ótima".

## 6. Fases

Cada fase termina com uma demonstração que se pode ver funcionando.

| Fase | Marcos do manuscrito | Entrega e demo |
|---|---|---|
| **F0 Fundação** | — | Monorepo, workspace, CI, perfis (`tiny-line`, `adaptive-line`, `grid-3x3`, `heavy-hex-mini`), harness de conformidade. |
| **F1 Física** | S1 | `qf-sim` (statevector + matriz densidade); testes do §14.1 e dos Apêndices A/A.1 passando. |
| **F2 Linguagem** | S0, S2 | Parser, elaborador, tipos lineares, efeitos, IR SSA, diagnósticos ricos. Demo: `qf check` com erros coloridos e sugestões. |
| **F3 Síntese** | S3, S5 | Malha, ASE, oráculo GF(2), escalonador, contratos, QFC/JCS. Demo: a demo-assinatura do §3. |
| **F4 Superfícies** | S4 | CLI completa, MCP (testado com o Claude Code), LSP. |
| **F5 Studio** | — | Os 9 painéis do §4. Começa em paralelo assim que a `qf-api` de F2 estabiliza. |
| **F6 Extensões** | S6, S7, S9 | Teleportação intramódulo completa, exportação OpenQASM 3, ruído (Kraus), laboratório relacional (somente simulador, rotulado experimental). |
| *Fora do escopo inicial* | S8 | QEC real, protocolos distribuídos executáveis, GPU. Entram como perfis "pesquisa", que rejeitam os tipos em vez de fingir suporte (E3002), conforme o §9. |

## 7. Lacunas e ambiguidades na especificação (decidir antes de codificar)

1. **Vazamento de qubit:** um qubit que chega ao fim do escopo sem `discard` nem `return` não tem código de diagnóstico. Proposta: **E1005**.
2. **Tipo de `measure` em vetor:** `measure q` com `q: qubit[N]` produz `bit[N]`; precisamos definir a comparação `m == 1` para `bit[N]` (proposta: erro de tipo; exigir índice).
3. **Ambiguidade porta × chamada:** a gramática resolve pelo conjunto de palavras reservadas (`h`, `x`…), logo identificadores como `x` ficam proibidos para variáveis. Proposta: manter, com diagnóstico amigável.
4. **Semântica de `parallel`:** falta definir o diagnóstico para recursos sobrepostos. Proposta: **E1006**.
5. **`duration` ausente:** confirmar que qualquer `require latency` vira W4002 (inconclusivo). É coerente com o §7.2 e rende uma boa demo.
6. **Unidades:** normalizar internamente para picossegundos inteiros (evita ponto flutuante no QFC/JCS).

**Resolução (revisão 4 do manuscrito):** os seis pontos foram adotados como propostos e registrados no próprio manuscrito — E1005 e E1006 no §6.2; vetores de bits lidos como inteiro *little-endian* (comparação `m == 2` válida, em vez de erro de tipo), nomes de portas reservados, durações ausentes → W4002 e picossegundos inteiros no §11 e §7.2 —, junto com a produção `error` de `fabric` e o formato QFC normativo. Cada mudança é marcada "Revisão 4" no texto.

## 8. Riscos

| Risco | Mitigação |
|---|---|
| Escopo grande | Fases com demo; núcleo pequeno e verificado antes de crescer (§15). |
| Versão do `rmcp` | Fixar a versão e ter testes de contrato dos schemas; o MCP é opcional e a CLI nunca depende dele. |
| Desempenho | Motor nativo com `rayon`; limites explícitos de qubits/RAM por orçamento (28 qubits = 4 GiB, conforme §12.2). |
| Explosão da busca exata | Oráculo só para n ≤ 5 com timeout; acima disso, heurística rotulada "viável", nunca "ótima". |
