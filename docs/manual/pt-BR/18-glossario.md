# 18. Glossário

[Índice](README.md) · Anterior: [Diagnósticos](17-diagnosticos.md)

Termos usados neste manual, com o equivalente em inglês usado pela versão inglesa, pelas ferramentas e pela literatura. Identificadores e palavras reservadas não são traduzidos.

| Termo | Em inglês | Definição | Capítulo |
|---|---|---|---|
| Acoplador comutável | Switchable coupler | Aresta de uma malha que pode ser ligada ou desligada durante a execução (`switchable`). | [9](09-malhas.md) |
| Adjunto | Adjoint | Inversa de uma operação unitária, U†; obtida com `adjoint`. | [5](05-unitarios-e-adjunto.md) |
| Ancilla | Ancilla | Qubit auxiliar alocado para um cálculo intermediário; precisa ser liberado explicitamente. | [8](08-propriedade-linear-e-efeitos.md) |
| Callable | Callable | Módulo ou bloco `unitary`: aquilo que pode ser chamado. | [2](02-arquivos-e-versao.md) |
| Capacidade | Capability | Operação que uma malha realiza diretamente: uma porta do núcleo, `measure` ou `reset`. | [9](09-malhas.md) |
| Conjunto de Pareto | Pareto set | Candidatos não dominados: nenhum é melhor que outro em todas as métricas. | [11](11-resultados-de-sintese.md) |
| Constante de elaboração | Compile-time constant | Valor calculado durante a elaboração, sem depender de medição. | [3](03-tipos-e-expressoes.md) |
| Contrato de Síntese | Synthesis Contract | Restrições obrigatórias, objetivos de otimização e diretrizes de posicionamento de uma implantação. | [10](10-implantacoes-e-contratos.md) |
| Diagnóstico | Diagnostic | Erro (`E…`) ou aviso (`W…`) com código estável, posição, regra e, quando possível, sugestão. | [17](17-diagnosticos.md) |
| Difusão | Broadcasting | Aplicação de uma porta elemento a elemento quando os operandos são vetores. | [6](06-portas.md) |
| Efeito | Effect | Classe de ação de uma instrução: U, A, M, D, C, Q, R ou O. | [8](08-propriedade-linear-e-efeitos.md#efeitos) |
| Elaboração | Elaboration | Expansão estática do programa: instanciação de genéricos, expansão de chamadas, desenrolamento de laços e verificação das regras. | [4](04-modulos.md) |
| Evidência QFC | QFC evidence | Documento JSON canônico e com hash que registra uma compilação e seu veredito. | [13](13-evidencia-qfc.md) |
| Implantação | Deployment | Associação de um módulo a uma malha (`deploy`), com seu Contrato de Síntese. | [10](10-implantacoes-e-contratos.md) |
| Limite de elaboração | Elaboration limit | Número máximo de passos da elaboração (2²⁰); excedê-lo é E1020. | [15](15-limites.md) |
| Malha | Fabric | Modelo do hardware-alvo: sítios, arestas, capacidades, durações e erros. | [9](09-malhas.md) |
| Métrica | Metric | Grandeza de um plano citada por um contrato, como `qubits`, `latency` ou `risk`. | [10](10-implantacoes-e-contratos.md#métricas) |
| Módulo | Module | Unidade de computação que aloca, mede, controla e devolve resultados. | [4](04-modulos.md) |
| Módulo de nível superior | Top-level module | Módulo elaborado diretamente por `qf run`, `qf circuit`, `qf export` ou por uma implantação. | [4](04-modulos.md) |
| Plano | Plan | Circuito físico sobre os sítios de uma malha, com mapas, escalonamento e métricas. | [11](11-resultados-de-sintese.md) |
| Política de roteamento | Routing policy | Estratégia usada para interações entre sítios não vizinhos: `swap`, `swap-restored`, `bridge` ou `clean-transfer`. | [11](11-resultados-de-sintese.md#posicionamentos-e-políticas) |
| Propriedade linear | Linear ownership | Regra pela qual cada qubit tem exatamente um dono, não é copiado e não é abandonado. | [8](08-propriedade-linear-e-efeitos.md) |
| Relatório de tradução | Translation report | Lista de entradas `info` e `loss` produzida por `qf import` e `qf export`. | [14](14-openqasm.md) |
| Reprodução | Reproduction | Recompilação da fonte que deve gerar um QFC idêntico byte a byte (`qf verify --source`). | [13](13-evidencia-qfc.md) |
| Restrição obrigatória | Hard constraint | Condição `require` que todo plano aceito satisfaz; avaliada em lógica de três valores. | [10](10-implantacoes-e-contratos.md) |
| Rótulo de porta | Port label | Identidade estável de um qubit, exportada com `@port`, usada por `place`. | [4](04-modulos.md) |
| Rótulo de qualidade | Quality label | `optimal`, `best_found`, `inconclusive`, `proven_infeasible` ou `no_plan_found`. | [11](11-resultados-de-sintese.md#rótulos-de-qualidade) |
| Sítio | Site | Posição física de uma malha que pode conter um qubit. | [9](09-malhas.md) |
| Valor de execução | Run-time value | Valor clássico que depende de um resultado de medição; só inteiros e booleanos. | [3](03-tipos-e-expressoes.md) |
| Veredito | Verdict | Resultado do verificador independente: `verified`, `failed` ou `inconclusive`. | [12](12-verificador.md#vereditos) |
| Verificador independente | Independent verifier | Componente que verifica de novo o plano escolhido pelo sintetizador, sem confiar nele. | [12](12-verificador.md) |

## Especificação

- Manuscrito, [Apêndice B — Glossário técnico e convenções editoriais](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#apêndice-b--glossário-técnico-e-convenções-editoriais).
