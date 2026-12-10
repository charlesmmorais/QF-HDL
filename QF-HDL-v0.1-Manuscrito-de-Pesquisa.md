# QF-HDL
## Uma linguagem de descrição de arquiteturas quânticas reconfiguráveis
### Fundamentos, estado da arte, projeto de linguagem e compilação orientada por intenção

**Projeto Q-Fabric — Manuscrito técnico de pesquisa, versão 0.1 — revisão editorial e técnica 7**  
**Data e revisão:** 10 de dezembro de 2026 — revisão 7 da especificação em elaboração v0.1. Compatível com os exemplos da revisão 6, sem alteração da EBNF; torna estrita a métrica `risk`, define `qubits`, exige que o verificador recalcule todas as métricas, limita a elaboração (E1020) e condiciona a exportação física ao veredito do verificador (§6.2, §7.2, §7.4, §11). Há implementação de referência experimental; ainda não há release estável.  
**Estado:** proposta científica e especificação preliminar, acompanhada de uma implementação de referência experimental em Rust (sem release estável); não constitui padrão ratificado nem dispositivo físico.

> A complexidade de decidir como executar um programa quântico deve residir principalmente no compilador e no modelo de arquitetura, e não no código que o usuário precisa escrever. Descrever o que se quer construir, onde pode ser implementado e quais garantias são necessárias deve ser mais simples que descrever manualmente cada decisão de roteamento.

## Resumo

Propõe-se QF-HDL (Quantum Fabric Hardware Description Language), uma linguagem textual para descrever arquiteturas quânticas reconfiguráveis virtuais e seus programas, com motor de compilação e simulação previsto em Rust. Ao contrário de uma notação exclusivamente de circuitos, a proposta adota três entidades: **malha** (capacidades e recursos), **módulo** (semântica computacional) e **implantação** (Contrato de Síntese: restrições obrigatórias e objetivos de otimização). Tipos lineares e efeitos explícitos distinguem evolução unitária, medição, descarte, reconfiguração e comunicação. O compilador pode escolher portas diretas, SWAP, portas-ponte, reconfiguração, movimentação ou teleportação quando o alvo e a política permitirem. Perfis extensíveis representam tecnologias de qubits, correção de erros e restrições físicas. Prevê-se um servidor integrado do Model Context Protocol (MCP) para que agentes de inteligência artificial (IA) consultem, escrevam e validem código pela mesma interface de programação (API) utilizada pela interface de linha de comando (CLI). A contribuição da integração constitui uma hipótese de pesquisa a ser avaliada mediante benchmarks (testes comparativos de desempenho), verificação e experimentos de usabilidade; não se reivindica ineditismo absoluto.

**Palavras-chave:** hardware description language; quantum compilation; field-programmable qubit arrays (FPQA); linear ownership; quantum error correction; entanglement; teleportation; Rust; Model Context Protocol.

**Registro da revisão 3.** A análise técnica independente recebida em 09/12/2026 motivou correções de mínimos de roteamento, critérios comparativos, medição, encapsulamento, EBNF e documentação. Adotamos ASE e análise ciente de estado como propostas; preservamos exemplos SWAP como didática, o tempo relacional como laboratório separado e a lexicografia exata no núcleo. A tolerância percentual fica experimental. O parser Python e as verificações matemáticas foram executados localmente; bibliografia e protocolos de benchmarking permanecem sujeitos a revisão e pré-registro. Não há dados de desempenho comparativo do motor.

**Registro da revisão 4.** A implementação de referência (compilador, simulador, verificador, CLI, servidores MCP e LSP e o ambiente QF Studio) expôs lacunas que a revisão 3 deixava abertas. Esta revisão as resolve no próprio texto, sem alterar silenciosamente o significado de programas válidos: (i) a EBNF ganha a produção `error` de `fabric`, usada pela métrica de risco (§7.2, §11); (ii) o catálogo de diagnósticos passa a enumerar os códigos da análise léxica, da elaboração e do contrato (§6.2); (iii) ficam normativas a comparação de vetores de bits, a reserva dos nomes de portas, o diagnóstico de `parallel`, o tratamento de durações ausentes e a representação de tempo em picossegundos inteiros (§11); (iv) o formato QFC é fixado — esquema, domínio do hash e verificação de reprodução (§7.3); (v) os rótulos de qualidade da solução e o escopo de otimalidade passam a ter nomes estáveis (§12.4); (vi) registram-se o estado do ASE (§7.4), do workspace (§12.1) e do MCP (§13). O Apêndice A.3 lista o que a implementação verifica automaticamente e o Apêndice C.1 descreve o teste diferencial entre o parser Rust e o reconhecedor desta especificação. Continua não havendo dados de desempenho comparativo, benchmarks pré-registrados ou execução em hardware.

**Registro da revisão 5.** Um parecer técnico-científico independente, recebido em 10/12/2026, avaliou o manuscrito inteiro. A revisão 5 incorpora o que ele apontou e que o texto ainda não registrava, sem alterar a EBNF nem o significado de programas: (i) três precedentes bibliográficos — a QHDL fotônica de Tezak et al. (§2.2) e os sistemas de tipos de Twist e Qunity (§2.5); (ii) o escopo formal ainda aberto do sistema de tipos (§6.2); (iii) a ausência de erro por ociosidade na métrica `risk` e uma extensão proposta (§7.2); (iv) os limites numéricos do verificador independente e o plano de verificação para a hipótese H2 (§7.4); (v) a falta de expressão, na gramática de `fabric`, das restrições geométricas de arranjos de átomos neutros (§2.12); (vi) a impossibilidade atual de chamar um módulo com resultado, como `Teleport`, a partir de outro módulo (E1018, §8.2). O parecer também confirmou pontos já tratados (comparação com OLSQ-DPQA e Enola em §2.12, linhas de base SABRE, Qiskit e TKET em H2, definição de `risk` em §7.2), que não mudam. Nada nesta revisão é resultado experimental novo.

**Registro da revisão 6.** O mesmo parecer apontou a ausência de chamadas a módulos com resultado ou com parâmetros genéricos (E1018, registrada na revisão 5) como a principal lacuna de modularidade: o módulo de teleporte da §8.2 não podia ser chamado de outro módulo. A revisão 6 fecha essa lacuna: a produção `let` aceita uma chamada (`let r = Teleport(q);`) e as chamadas aceitam argumentos genéricos (`Ghz<3>(q);`), com regras de propriedade linear para o resultado (§8.2, §11). O E1018 fica restrito a parâmetros clássicos sem fonte de valores (§6.2). Programas válidos na revisão 5 mantêm o significado. A revisão 6 também corrige três frases de revisões anteriores que já não correspondiam à implementação de referência (§5, §8.2, §11).

**Registro da revisão 7.** Duas análises técnicas independentes da revisão 6, recebidas em 10/12/2026, inspecionaram também o código da implementação de referência. Confirmamos nele quatro defeitos e os corrigimos, sem alterar a EBNF nem o significado de programas: (i) o verificador independente herdava do compilador as métricas `qubits`, `depth`, `risk` e `swaps` e avaliava os requisitos sobre elas; agora recalcula todas a partir do plano físico e da malha, compara-as com a alegação do plano e trata `swaps` como desconhecida, por não ser atribuível sem a lógica de roteamento (§7.4); (ii) `risk` era somada apenas sobre as capacidades com taxa declarada, de modo que um plano podia satisfazer `require risk` sem contar a porta mais ruidosa; agora é desconhecida se faltar a taxa de qualquer operação usada, como já ocorria com `latency` (§7.2); (iii) a elaboração, que desenrola laços e expande chamadas, não tinha limite de trabalho; agora para com E1020 (§6.2, §11); (iv) a exportação OpenQASM 3 do plano físico não consultava o veredito do verificador; agora recusa um plano refutado e registra o veredito no texto exportado (§7.4). A métrica `qubits` recebe definição precisa (§7.2), e a equivalência passa a ser descrita como verificação numérica por enumeração de ramos, dentro de limites de recursos e tolerância declarados, e não como equivalência exata (§7.4). Nada nesta revisão é resultado experimental novo.

**Convenções de evidência.** Publicado: resultado relatado em fonte primária. Proposto: desenho deste manuscrito. Hipótese: questão cujo resultado depende de experimentação. Implementado (desde a revisão 4; acréscimos até a revisão 7): comportamento da implementação de referência, coberto pelos testes automatizados do Apêndice A.3, nos limites ali declarados; não equivale a prova formal. Verificado localmente: os cálculos do Apêndice A e a análise sintática do Apêndice C, nos limites explicitados. O Apêndice B reúne a terminologia adotada. A revisão dirigida, até 09/12/2026, usa artigos, preprints identificados e documentação oficial; certas fontes foram acessadas somente por resumo. Não é revisão sistemática exaustiva nem reproduz os experimentos físicos.

---

# Parte I — Fundamentos e estado da arte

## 1. Uma arquitetura, não apenas um circuito

O FPGA (*field-programmable gate array*, matriz de portas programável em campo) clássico contém recursos fixos cuja função e conectividade podem ser configuradas. A analogia quântica é útil, mas não literal. Uma tabela de consulta (LUT, *look-up table*) clássica realiza uma função booleana; um bloco quântico efetua uma transformação sobre um estado conjunto. Um sinal clássico pode alimentar múltiplos destinos (*fan-out*); um estado quântico desconhecido não pode ser arbitrariamente clonado.

Q-Fabric é um FPGA **virtual**: ambiente clássico para projetar e simular arquiteturas quânticas. Não cria qubits físicos, nem proporciona vantagem quântica inerente, nem elimina a complexidade exponencial da simulação geral.

| Entidade | Significado |
|---|---|
| Qubit do programa | Referência abstrata a um subsistema quântico; não necessariamente codificado. |
| Qubit lógico codificado | Informação protegida por um código de correção de erros. |
| Sítio | Recurso físico ou virtual onde uma informação quântica pode residir. |
| QLB (*quantum logic block*) | Bloco lógico quântico que reúne recursos de processamento; não possui necessariamente um estado independente. |
| Acoplador (*coupler*) | Recurso que permite interações nativas entre sítios. |
| Canal clássico | Transmite bits, medidas e controle, com latência. |
| Canal quântico | Transfere informação quântica ou distribui emaranhamento segundo modelo declarado. |
| Configuração | Metadados de topologia, alocação e programa; não contém automaticamente o estado de qubits ainda em uso. |

Um qubit puro é α|0⟩ + β|1⟩, com |α|²+|β|²=1. O estado puro de um sistema de n qubits é representado por um vetor em ℂ^(2^n); estados mistos requerem, em geral, uma matriz densidade. Para estados emaranhados, não existe em geral um vetor independente por qubit. Q-Fabric deve armazenar o estado conjunto numa representação matematicamente adequada, e não uma coleção de objetos isolados com duas amplitudes cada.

**Pergunta de pesquisa:** como oferecer uma linguagem fácil de aprender, capaz de implantar programas híbridos em arquiteturas heterogêneas, reconfiguráveis e conectadas, sem ocultar limitações relevantes de desempenho e física?

## 2. Genealogia intelectual: análise crítica dos estudos

### 2.1 QFPGA — Chen et al. (2013) [R01]

**Problema:** combinar capacidades de arquiteturas quânticas distintas em uma organização programável.  
**Lógica:** o modelo combina recursos de barramento quântico (*qubus*) e computação baseada em medição; blocos lógicos quânticos (QLB) e canais de roteamento quântico (QRC, *quantum routing channels*) compõem operações locais e globais.  
**Lição:** a malha é um objeto de projeto independente do circuito, e suas interações não são LUTs clássicas.  
**Limite:** o resumo apresenta a arquitetura e análise de desempenho, não demonstra um fluxo moderno de descrição por contratos de síntese verificáveis.  
**Decisão:** representar blocos, canais e transições permitidas como recursos explícitos; não transpor a semântica de fan-out clássico.

### 2.2 QHDL — Netzer e Markidis (2023) [R02]

**Problema:** integrar computação quântica a hardware digital e processamento de fluxos de dados (*streaming*).  
**Lógica:** organização estrutural semelhante a VHDL com entidades, portas e componentes. O compilador elabora a descrição estrutural; QSIM participa da co-simulação com GHDL. Interfaces sincronizadas ligam a simulação clássica à quântica. O trabalho demonstra Bell. A implementação inicial relata ausência de atrasos específicos de portas.  
**Lição:** preservar hierarquia e separar interfaces clássicas e quânticas.  
**Decisão:** oferecer sintaxe compacta de operações sobre valores lineares e derivar automaticamente conexões intermediárias. Como QHDL já nomeia uma linguagem existente, adotamos provisoriamente QF-HDL; não se trata de um fork nem se promete compatibilidade de gramática.  
**Precedente homônimo (revisão 5).** O nome é anterior a Netzer e Markidis: Tezak et al. [R60] chamaram de QHDL (*quantum hardware description language*) um subconjunto estrutural de VHDL para circuitos fotônicos quânticos, cujas descrições são convertidas em equações de movimento de componentes de entrada e saída no formalismo (S, L, H) de Gough e James. O domínio é outro (redes ópticas em tempo contínuo, não programas sobre qubits), mas o precedente reforça a escolha de um nome distinto.

### 2.3 QHDL integrada — Netzer, Hegde, Peng e Markidis (2026) [R03]

**Problema:** realimentação clássica e quântica com baixa latência.  
**Lógica:** evolução da linguagem com compilador, depurador e co-simulação; interfaces síncronas e módulos clássicos no nível de transferência entre registradores (RTL, *register-transfer level*). Os casos relatados incluem Bell, atraso dinâmico, transformada quântica de Fourier (QFT) e teleportação.  
**Lição:** integração híbrida, medição intermediária e teleportação têm precedentes diretos; não são inovações isoladas nossas.  
**Oportunidade:** investigar uma implantação declarativa separada do circuito, explorando automaticamente topologias, estratégias e custos, com evidências de validade.  
**Limitação da revisão:** resumo e metadados consultados; texto integral do artigo de 2026 não acessível nesta busca.

### 2.4 OpenQASM 3 — Cross et al. (2022) [R04]

**Problema:** descrever circuitos e experimentos com controle clássico em tempo real, duração e calibração.  
**Lógica:** linguagem imperativa com tipos clássicos/quânticos, controle de fluxo, medidas, modificadores de portas, restrições temporais e calibração. O repositório oficial consultado identifica a especificação 3.1.  
**Lição:** não reinventar um formato portável para circuitos.  
**Decisão:** importar/exportar subconjuntos documentados de OpenQASM; manter em QF-HDL a descrição da malha e dos recursos, bem como os contratos de síntese. Exportação incompatível deve falhar, nunca eliminar silenciosamente efeitos.

### 2.5 Quipper (2013), Q# e Silq (2020) [R05–R07]

Quipper separa geração de circuitos e execução. Q# disponibiliza operações e modificadores de inversão e controle quando suportados. Silq aborda a dificuldade de remover temporários quânticos por meio de *uncomputation* (reversão de cálculos auxiliares) segura e regras de tipos.

**Decisão:** módulos parametrizáveis, inversão de operações unitárias, ciclo de vida explícito de qubits auxiliares (*ancillas*). A primeira versão prevê uncomputation explícita ou transformações reconhecidas; não promete inferência geral de Silq. Retirar um qubit não é liberar uma variável qualquer: pode afetar o estado conjunto.

**Revisão 5 — pureza e separabilidade.** Twist [R61] introduz um sistema de tipos para pureza — a avaliação de uma expressão não depende de resultados de medição de qubits que ela não possui — e o usa para raciocinar de forma correta sobre emaranhamento, combinando análise estática e verificação em tempo de execução. Qunity [R62] unifica construções clássicas e quânticas numa sintaxe com semântica denotacional que garante validade quântica, e compila para OpenQASM. Ambos tratam, no nível de tipos, a pergunta que a análise ciente de estado (§7.4) responde por fatos conservadores: se um qubit auxiliar voltou a |0⟩ sem emaranhamento residual. A QF-HDL não reivindica esse resultado como próprio; usá-los como referência para formalizar os fatos Zero e de independência é trabalho futuro.

### 2.6 QWIRE, QSSA e VOQC/SQIR [R08–R10]

QWIRE oferece um núcleo para circuitos integrado a um host clássico. QSSA explora forma de atribuição estática única (SSA, *static single assignment*) para raciocinar sobre usos de recursos quânticos e otimizações. VOQC prova transformações de circuitos em Coq sobre a representação intermediária (IR, *intermediate representation*) SQIR.

**Lição:** um núcleo reduzido e semanticamente definido permite testes e verificações mais robustos do que uma DSL extensa sem fundamento formal.  
**Decisão:** QF-IR terá SSA linear, efeitos e verificação independente. No início, regras locais e verificação exaustiva em instâncias pequenas; integração com assistentes de prova é extensão. Nem SSA nem Rust, isoladamente, demonstram a correção de um compilador.

### 2.7 QIR e Calyx [R11–R12]

A QIR (*Quantum Intermediate Representation*), baseada em LLVM, integra linguagens e alvos. Calyx combina descrição estrutural de hardware e fluxo de controle, útil para otimização de aceleradores clássicos.

**Decisão:** manter camadas de IR distintas, evitando depender de LLVM/MLIR no primeiro compilador. QIR será interoperabilidade posterior, por perfis. Estrutura e controle serão unidos no planejamento, não confundidos no código do usuário.

### 2.8 Compilação restrita e SABRE [R13–R14]

A revisão de Chong, Franklin e Martonosi identifica a tensão entre ocultar detalhes de hardware e expor os que afetam desempenho. Compiladores orientados por restrições já usam solucionadores de restrições (*solvers*) para mapear, inserir roteamento e agendar operações. SABRE emprega heurística de SWAP para reduzir sobrecarga de conectividade.

**Decisão:** mapeamento automático por padrão, posicionamento fixo opcional, busca exata em pequenas instâncias e heurística escalável nas maiores. A contribuição não é inventar otimização por restrições, mas testar se a combinação de simplicidade, integração de alternativas e explicação melhora o fluxo de engenharia.

### 2.9 Átomos reconfiguráveis e Atomique [R15–R17]

Bluvstein et al. demonstram processamento em arranjos de átomos neutros divididos em zonas. Atomique considera mapeamento, movimentação e escalonamento; MQT QMAP documenta compiladores que levam em conta zonas e movimento.

**Lição:** topologia dinâmica é mais rica que grafo estático. Mover um átomo, habilitar um acoplador, aplicar SWAP ou teleportar informação são ações distintas.  
**Decisão:** topologia versionada, transições declaradas, custo e restrições. Proibir conexões não declaradas pelo perfil e movimentação sem custo, exceto em um perfil ideal explicitamente definido.

### 2.10 NetQASM, Qoala e computação distribuída [R18–R21]

NetQASM define arquitetura de conjunto de instruções (ISA) híbrida para nós de rede quântica. Qoala aborda execução e escalonamento de aplicações; propostas de rede consideram pares emaranhados com vida limitada. Main et al. demonstraram computação distribuída por enlace óptico (Nature, 2025).

**Lição:** geração de pares, espera, disponibilidade, perda e comunicação clássica precisam participar do escalonamento.  
**Decisão:** modelar pares como recursos consumíveis e canais clássicos como dependências. A sintaxe de teleportação será um protocolo reduzido às primitivas, não uma transferência sem pré-condições nem uma cópia.

### 2.11 Page–Wootters e dinâmica relacional [R22–R23]

Page e Wootters investigam evolução relativa a relógios internos. Höhn, Smith e Lock demonstraram equivalência de três abordagens de dinâmica relacional sob hipóteses apropriadas.

**Decisão:** laboratório separado de estados condicionais e referências temporais internas. A teoria não elimina o clock do computador físico que executa o simulador, nem prova que o Universo inteiro seja atemporal.

### 2.12 FPQA/DPQA, OLSQ e Enola [R48–R50]

Tan e Cong apresentam OLSQ para síntese de layout com abordagens exata e aproximada. Tan, Bluvstein, Lukin e Cong formulam a síntese em arranjos de qubits reconfiguráveis (*dynamically field-programmable qubit arrays*, DPQA) como problema de satisfatibilidade de teorias (SMT). A discretização e as restrições físicas delimitam a validade da busca. Enola decompõe a compilação em escalonamento, posicionamento e roteamento; usa coloração de arestas para limitar o número de estágios de interação em condições definidas pelos autores.

**Lição:** a escolha de topologia e o escalonamento devem ser avaliados conjuntamente; aproximações eficientes e busca exata têm papéis complementares. **Decisão:** adotar busca exata como oráculo em instâncias pequenas, comparar heurísticas sob orçamento idêntico e registrar a diferença de escopo entre o modelo virtual e as arquiteturas de átomos neutros. FPQA/DPQA tem precedentes expressos nesses trabalhos; não atribuímos a origem absoluta do termo sem pesquisa histórica específica.

**Revisão 5 — limite de expressividade.** Em arranjos de átomos neutros, as restrições dominantes são geométricas e dinâmicas: linhas e colunas de defletores acusto-ópticos (AOD) não podem se cruzar, o transporte aquece e pode perder átomos conforme distância e aceleração, e as interações de Rydberg ocorrem em zonas, muitas vezes de forma global. A gramática de `fabric` da v0.1 descreve um grafo de sítios, acopladores comutáveis, capacidades, durações e taxas de erro; não tem posições, zonas nem transições de movimento, e o motor não sintetiza movimentação (§7.4). Uma extensão por perfil com posições, zonas e movimentos permitidos é proposta, não especificada. Até lá, comparações com compiladores DPQA (H2) ficam restritas a instâncias cujas restrições a malha consegue expressar, e essa restrição deve ser relatada.

### 2.13 IR, linguagens e compiladores de produção [R51–R55]

Guppy oferece programação quântica com verificação de tipos e controle dependente de medição; HUGR representa operações em grafos hierárquicos. O objeto Target do Qiskit declara instruções, conectividade e propriedades como duração e erro. TKET fornece uma referência adicional de compilação e mapeamento. Bloqade/Kirin e suas ferramentas de movimentação de átomos constituem outra referência para compilação dependente da arquitetura.

**Lição:** linguagem com segurança de qubits, IR hierárquica, perfis de hardware e compilação por movimentação têm precedentes independentes. **Decisão:** não reivindicar novidade nessas peças. A hipótese da QF-HDL é a integração verificável de contratos declarativos, múltiplas estratégias, análise de propriedades de estado e explicação. Comparações experimentais devem fixar versões e explicitar subconjuntos exportáveis, sem atribuir capacidades não testadas aos concorrentes.

**Limite:** revisão dirigida de resumos, metadados e documentação oficial; não foram executados esses compiladores nesta revisão.

## 3. Fronteiras tecnológicas dos qubits (2025–2026)

Número de qubits não define sozinho a maturidade. Fidelidade, duração, conectividade, coerência, perda, leitura, correção de erros e estabilidade precisam ser considerados. Resultados de modalidades distintas não são automaticamente comparáveis.

| Estudo | Resultado científico selecionado | Requisito para a linguagem |
|---|---|---|
| Willow [R24], Nature 2025 | Memórias de código de superfície abaixo do limiar, incluindo uma memória de distância 5 com decodificador em tempo real e outra de distância 7. | Ciclos de síndrome, decodificador, topologia e erro lógico. |
| Controle adaptativo [R25], Nature 2026 | Uso de aprendizado por reforço (RL) para controle da correção de erros quânticos (QEC); melhoria relatada diante de deriva induzida. | Calibração versionada, política limitada e verificável. |
| Átomos neutros [R26], Nature 2026 | Até 448 átomos reconfiguráveis para implementar elementos fundamentais de arquitetura tolerante a falhas. | Zonas, movimentação, perda e reservas de recursos. |
| Íons [R27], Nature 2026 | Processador de 98 qubits físicos baseado em QCCD (*quantum charge-coupled device*), com conectividade todos a todos (*all-to-all*). | Conectividade lógica ampla não significa paralelismo irrestrito. |
| Íon único [R28], Nature Physics 2026 | Correção em um único íon no protocolo estudado, reduzindo erro e estendendo vida. | Códigos não restritos a agrupamentos de qubits binários. |
| Spin em silício [R29–R30], 2026 | Controle digital e altas fidelidades de portas de um qubit em arranjos pequenos; controle simultâneo é desafio. | Linhas compartilhadas, interferência cruzada (*crosstalk*), restrições de escalonamento. |
| Fotônica [R31–R32], Nature 2025 | Integração de componentes e fusão e enlaces; determinadas fidelidades são condicionais à detecção. | Eventos probabilísticos, sinalização de sucesso (*heralding*), perda e probabilidade de sucesso distinta da fidelidade. |
| Bosônicos [R33], Nature Communications 2026 | Proposta de controle lógico semitransparente à perda; não equivale a demonstração de universalidade tolerante a falhas. | Modos, truncamento e ruído enviesado; backends distintos. |
| Qudits [R34], Nature 2025 | Correção de qudits além do ponto de equilíbrio (*break-even*) no experimento publicado. | Tipo futuro de dimensão genérica. |
| qLDPC (*quantum low-density parity-check*) [R35], Nature Physics 2026 | Dois códigos de baixa sobrecarga em processador de 32 qubits e interações não locais. | Grafo de estabilizadores, códigos, agenda e custo de conexões. |
| Topológicos [R36], Nature 2025 | Medida interferométrica de paridade; não comprova por si qubit topológico universal protegido. | Perfil de pesquisa sem prometer proteção topológica demonstrada. |
| Código de cor (*color code*) [R37], preprint outubro de 2026 | Relato de supressão abaixo do limiar em códigos de cor e operações Clifford. | Comparação de código; evidência preliminar identificada. |

A revisão de modalidades publicada em julho de 2026 [R38] ajuda a contextualizar essas famílias. Cada artigo fornece evidência específica; não se atribuem valores de desempenho genéricos a uma modalidade inteira.

### 3.1 Quatro dimensões de evolução

- **Informação:** qubit, futuro qudit de dimensão d, modo bosônico.
- **Proteção:** qubit de algoritmo versus qubit lógico codificado.
- **Transporte:** sítio fixo, sítio móvel, acesso a pares, comunicação clássica.
- **Controle:** portas nativas, interferência, medições, realimentação (*feedback*) e calibração.

Propõe-se o tipo abstrato qubit como capacidade linear e perfis com capacidades distintas. Tipos futuros: `logical<Code>`, `qudit<D>`, `mode<Basis,Cutoff>`, `pair`, `syndrome` e `frame`. A implementação inicial terá como escopo a simulação de qubits binários ideais; não simulará todos esses fenômenos físicos. Perfis virtuais ideais ou hipotéticos serão rotulados.

---

# Parte II — Projeto da linguagem

## 4. A contribuição proposta: programação por intenção verificável

| Camada | Pergunta | Exemplo |
|---|---|---|
| Módulo | O que construir? | Correlação Bell. |
| Malha | Onde executar? | Sítios e interações. |
| Implantação e Contrato de Síntese | Que restrições e objetivos considerar? | Até 3 sítios; minimizar portas de dois qubits. |
| Plano | Como executar? | Alocação, SWAP, portas (*gates*) e escalonamento. |
| Evidência | Por que a configuração é válida? | Permutação final, checagem, limites e estimativas. |

**Hipótese central:** composição de tipos lineares, contratos de síntese, topologia mutável, escolha de estratégias e explicação verificável pode oferecer maior simplicidade e portabilidade sem prejudicar o desempenho, comparativamente a referências de avaliação (*baselines*) adequadas. Os componentes têm precedentes. A prioridade é medir a integração, não reivindicar pioneirismo.

Princípios: sintaxe progressiva; respeito às leis físicas acima da conveniência; tipos lineares; efeitos explícitos; compilação independente de IA; verificação a cada camada; portabilidade mediante capacidades declaradas (*capabilities*); rastreabilidade de custos e evidências; interoperabilidade.

## 5. Aprender a QF-HDL

Os exemplos a seguir usam a sintaxe da v0.1. **Revisão 6:** reunidos num único arquivo, passam na verificação completa da implementação de referência (`qf check`, sem erros nem avisos, conferido por `crates/qf-cli/tests/manuscript.rs`); o Apêndice C.1 testa apenas a análise sintática de cada fragmento.

### 5.1 Primeiro circuito

~~~qfhdl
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
~~~

A declaração `qubit` aloca um qubit no estado |0⟩. A porta Hadamard (H) prepara uma superposição; a porta NOT controlada (CX ou CNOT) produz, neste circuito, o estado de Bell (|00⟩+|11⟩)/√2. Medição retorna 00 ou 11 com p=0,5 em execução ideal. A medição sempre preserva a capacidade quântica, agora condicionada ao resultado; o descarte explícito a encerra. A ordem das saídas é [a,b]. Os rótulos públicos ctrl e target são opcionais e independem dos nomes locais.

### 5.2 A malha e a implantação

~~~qfhdl
fabric TinyLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
}
deploy Bell on TinyLine {
    require qubits <= 3;
    prefer minimize two_qubit_gates;
}
~~~

O compilador pode alocar a e b em sítios adjacentes; não deve inserir SWAP desnecessário. Para investigar roteamento, fixe as posições iniciais:

~~~qfhdl
deploy Bell on TinyLine {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    prefer minimize two_qubit_gates;
}
~~~

Uma estratégia consiste em aplicar SWAP(0,1), CX(1,2) e ajustar a correspondência entre sítios físicos/virtuais e saídas lógicas. O sítio intermediário deve estar disponível ou seu estado deve ser contabilizado no mapeamento. Se o layout final precisar ser restaurado, poderá acrescentar outro SWAP. Cada SWAP decompõe-se em três CX com sentidos alternados quando ambas as direções são suportadas. Trata-se de uma estratégia, não de limite inferior; a seção 7.1 apresenta alternativas. A linguagem não exige que o usuário escreva essas portas quando já expressou intenção e alvo.

### 5.3 Controle dinâmico

~~~qfhdl
module ResetByFeedback() -> bit {
    qubit q;
    h q;
    let m = measure q;
    if m == 1 { x q; }
    let result = measure q;
    discard q;
    return result;
}
~~~

A medição intermediária produz um bit clássico e mantém a referência a q, agora em um estado condicionado ao resultado. O plano aguarda esse resultado antes da porta condicional. Idealmente, o resultado final é zero. Num alvo realista, latência e ruído devem ser considerados.

### 5.4 Hierarquia e reversibilidade

~~~qfhdl
unitary Prepare(inout qubit q) {
    h q;
    rz(pi/4) q;
}
module Echo() -> bit {
    qubit q;
    Prepare(q);
    adjoint Prepare(q);
    let result = measure q;
    discard q;
    return result;
}
~~~

O compilador deriva a inversão de uma operação unitária pela inversão da ordem e aplicação da adjunta (transposta conjugada) de cada porta. Medição, perda e reset não são invertíveis em geral. O resultado ideal de Echo é zero.

### 5.5 Parametrização

~~~qfhdl
module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}
~~~

Uma implantação genérica pode fixar um elemento de um recurso publicado, sem expor os nomes locais:

~~~qfhdl
deploy GHZ<3> on TinyLine {
    place data[2] at 2;
    require qubits <= 3;
}
~~~

N ≥ 1; intervalo semiaberto e elaborado estaticamente. Todos os CX no laço compartilham q[0], logo não são automaticamente simultâneos. Futuras sínteses em árvore podem reduzir profundidade em topologia favorável. O bloco `parallel { h a; h b; }` exige recursos distintos — sobreposição é o erro E1006 (revisão 4) — e capacidade de simultaneidade no perfil.

## 6. Semântica e sistema de tipos

### 6.1 Estado

Σ = (ρ, Γq, Γc, M, G, R, τ, E).

ρ: matriz densidade conjunta ou representação equivalente; Γq: capacidades quânticas; Γc: valores clássicos; M: mapeamento; G: topologia ativa; R: reservas; τ: tempo modelado; E: eventos. O vetor de estado (*statevector*) é uma representação eficiente quando o estado é puro; para medidas, reset e ruído, o backend deve representar a dinâmica não unitária corretamente, por exemplo por trajetórias ou matriz densidade.

- Unitária: ρ' = UρU†, U†U=I.
- Medida: p_b = Tr(P_bρ); quando p_b > 0, ρ_b=P_bρP_b/p_b.
- Reset local: ρ' = |0⟩⟨0| ⊗ Tr_q(ρ), reordenando os fatores. Não se reseta arbitrariamente um vetor individual que é parte de estado emaranhado.
- Canal completamente positivo e preservador de traço (CPTP): ρ' = Σ_k K_kρK_k†, Σ_k K_k†K_k=I.
- Descarte: traço parcial ou destruição explicitamente representada.
- Realocação: atualização de M por operação permitida. Renomear identificadores não transfere estado físico.

### 6.2 Propriedade linear

Julgamento de tipo: Γc; Δ ⊢ stmt ⇒ Δ' ! ε. A parte clássica admite cópias; Δ contabiliza capacidades quânticas. Cada operação transforma o conjunto linear; ramos de execução mutuamente exclusivos precisam retornar recursos compatíveis.

**Revisão 5 — escopo formal.** Esta seção fixa o julgamento, os efeitos e o catálogo de diagnósticos, mas não apresenta as regras de inferência de cada instrução nem uma semântica operacional passo a passo da QF-IR; por isso, não se enuncia teorema de correção (progresso e preservação). A implementação de referência aplica as regras descritas em prosa e seus testes cobrem os casos do Apêndice A.3, o que não substitui a formalização, pré-requisito para submissão a um veículo de linguagens de programação.

| Efeito | Significado |
|---|---|
| U | Evolução unitária |
| A | Alocação/preparação |
| M | Medição |
| D | Descarte/reset |
| C | Controle e comunicação clássica/espera |
| Q | Distribuição de pares ou transferência quântica |
| R | Reconfiguração |
| O | Observação exclusiva de simulador |

A identificação longa usada na API corresponde a U=unitary, A=allocate, M=measure, D=discard_or_reset, C=classical_control_or_wait, Q=quantum_communication, R=reconfigure, O=simulator_observe.

Um bloco `unitary` não admite os efeitos M, D, C, Q, R ou O. No núcleo inicial, também não admite alocação interna (A); em extensão futura, um par de alocação e liberação de ancilla poderá ser permitido se a verificação demonstrar que ela retorna ao estado inicial, sem correlação com os demais qubits. SSA proposta:

~~~text
%q0, %q1 = q.alloc 2
%q2 = q.h %q0
%q3, %q4 = q.cx %q2, %q1
%b0, %q5 = q.measure_z %q3
%b1, %q6 = q.measure_z %q4
q.discard %q5
q.discard %q6
return %b0, %b1
~~~

O verificador deverá impedir a duplicação de referências proprietárias (*handles*), o uso após transferência de propriedade, o *aliasing* indevido de operandos (por exemplo, uma CX com o mesmo qubit como controle e alvo), a perda não contabilizada de ancillas e a leitura direta de amplitudes em hardware físico.

| Diagnóstico | Causa |
|---|---|
| E1001 | Dois usos incompatíveis da mesma referência linear a um qubit. |
| E1002 | CX com controle e alvo idênticos. |
| E1003 | Adjoint sobre operação não unitária. |
| E1004 | Recursos diferentes nos ramos sem encerramento válido. |
| E2001 | Interação sem realização viável no perfil. |
| E2002 | Habilitação de coupler inexistente. |
| E3001 | Inspeção de amplitudes solicitada em dispositivo físico. |
| E3002 | Tipo não suportado pelo backend. |
| E4001 | Restrição obrigatória comprovadamente violada pelo candidato. |
| W4002 | Restrição obrigatória não verificável (dados ausentes ou prova pendente); status inconclusivo, não autoriza execução verificada. |
| E4003 | Rótulo de posicionamento inexistente, índice inválido ou reserva incompatível. |

**Revisão 4 — códigos acrescentados.** A tabela acima preserva a numeração original. A implementação de referência usa também os códigos abaixo; o catálogo completo, com explicações, é dado e não texto livre (`qf explain <código>`, ferramenta MCP `qfhdl_explain`). Erros (E) impedem síntese e simulação; avisos (W) não impedem, mas são registrados nas evidências.

| Diagnóstico | Causa (revisão 4) |
|---|---|
| E0001 | Erro sintático; a mensagem nomeia o símbolo esperado. |
| E0002 | Comentário `/*` sem fechamento. |
| E0003 | Literal numérico inválido: sufixo diferente de `ns`, `us`, `ms`, `s` ou valor fora do domínio. |
| E0004 | Caractere fora da gramática léxica (identificadores são ASCII; outros textos só em comentários). |
| E0005 | Declaração de versão ausente, repetida ou fora do início. |
| E1005 | Qubit chega ao fim do escopo vivo, sem `discard` nem `return` (vazamento de ancilla). |
| E1006 | Instruções de `parallel` atuam sobre qubits não disjuntos. |
| E1007 | Chamada recursiva (a elaboração expande chamadas; recursão não termina). |
| E1008 | Índice elaborado fora do tamanho declarado. |
| E1009 | Nome não declarado no escopo. |
| E1010 | Expressão que deveria ser constante de elaboração (tamanho, índice, limite de laço, parâmetro de porta). |
| E1011 | `return` fora da última posição ou incompatível com o tipo declarado. |
| E1012 | Módulo com tipo de resultado sem `return`. |
| E1013 | Nome declarado duas vezes no mesmo escopo. |
| E1014 | Tipos incompatíveis numa expressão ou operando. |
| E1015 | Número de operandos ou parâmetros incorreto para a porta ou chamada. |
| E1016 | Versão da linguagem diferente de 0.1. |
| E1017 | Rótulo `@port` repetido no mesmo módulo. |
| E1018 | Parâmetro clássico sem fonte de valores: em módulo de nível superior (use um parâmetro genérico `const`) ou em bloco `unitary`. Desde a revisão 6, chamadas a módulos genéricos e a módulos com resultado fazem parte do núcleo. |
| E1019 | Efeito proibido em `unitary` (regra acima, agora com código próprio). |
| E1020 | Limite de elaboração excedido: desenrolar laços e expandir chamadas ultrapassa 1 048 576 passos (instruções, iterações e operações emitidas). |
| E2003 | Malha inválida: sítio fora do intervalo, laço, aresta duplicada, número de sítios não positivo, duração ou probabilidade de erro inválida. |
| W2004 | Capacidade nativa repetida. |
| W2005 | `duration` ou `error` atribuídos a capacidade não nativa. |
| W2006 | Malha com acopladores comutáveis e durações, mas sem `duration configure`: planos que reconfiguram não podem ser cronometrados. |
| E4004 | Métrica desconhecida em `require` ou `prefer`. |
| E4005 | Alvo de `deploy` (módulo ou malha) inexistente. |
| E4006 | Nenhum candidato do espaço explorado satisfaz as restrições obrigatórias; a mensagem declara o espaço explorado e não alega inviabilidade quando a busca não foi exaustiva. |

Vazamento (E1005) é erro, e não descarte implícito, porque abandonar um qubit emaranhado altera o estado conjunto dos demais; a correção sugerida (`discard` explícito) é marcada como verificada.

Erros trazem posição, trecho, regra e sugestões. Sugestões devem declarar se foram verificadas.

### 6.3 Equivalência

Para transformações unitárias, U_out ≈ exp(iφ) U_in após considerar as permutações de entrada e saída relevantes; não ignorar fases que se tornem relativas num contexto controlado. Com medições, comparar o instrumento quântico (transformações condicionadas aos resultados clássicos) e suas distribuições conjuntas, não apenas uma saída para uma entrada. Com ruído, separar equivalência do programa ideal da equivalência física de canais: duas realizações ideais iguais podem produzir erros muito diferentes.

## 7. Síntese e topologia reconfigurável

### 7.1 Malha dinâmica

~~~qfhdl
fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    // valores ilustrativos; não calibração medida
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}
~~~

G=(V,E) com recursos, capacidades, estado ativo e transições permitidas. Uma aresta não implica emaranhamento. A configuração não cria um recurso inexistente e deve incorporar duração, exclusividade e canais de erro quando o perfil os fornecer.

O compilador pode escolher porta direta, SWAP, porta-ponte (*bridge gate*) [R56], acoplador comutável, movimentação permitida ou protocolo de comunicação. A estratégia específica SWAP de ida + CX + SWAP de retorno da revisão anterior é válida, mas não ótima. O Apêndice A.2 contém a verificação exaustiva do mínimo de CX no modelo restrito: sítios em linha, CX em ambos os sentidos entre vizinhos, sem outras portas ou recursos, equivalência unitária para qualquer estado dos sítios e, quando permitido, permutação de saídas registrada.

| Cenário | SWAP sem restaurar / restaurado | Mínimo CX sem restaurar / restaurado |
|---|---|---|
| TinyLine (0,2) | 4 / 7 | 4 / 4 |
| AdaptiveLine (0,3), coupler desligado | 7 / 13 | 7 / 8 |

Uma ponte de quatro CX realiza CX(0,2) preservando o sítio intermediário para qualquer estado: CX(0,1), CX(1,2), CX(0,1), CX(1,2). Para quatro sítios, a busca em GL(4,2) (20.160 mapas lineares invertíveis) retorna uma solução de oito CX com layout restaurado. Não se trata de prova de ótimo sobre outros conjuntos de portas, medições ou recursos.

**Preparação de estados conhecidos não é síntese unitária genérica.** Quando recursos auxiliares comprovadamente inicializados em zero e livres de correlação estão disponíveis, preparar Bell em 0 e 2 requer uma construção de três CX, e preparar Bell em 0 e 3 pode usar cinco CX em três camadas (H no sítio 1; CX(1,2); CX(1,0) e CX(2,3); CX(0,1) e CX(3,2)). Os auxiliares voltam a zero. A construção é válida sob o contrato de preparação do estado conjunto e disponibilidade desses recursos, sem observações intermediárias. Não substitui uma CX remota arbitrária; tampouco afirma otimalidade geral dessa preparação.

| AdaptiveLine: estratégia | CX | Custo parcial ilustrativo |
|---|---:|---|
| SWAP, mapa final livre | 7 | 700 ns sequenciais |
| SWAP, mapa restaurado | 13 | 1.300 ns sequenciais |
| Ponte genérica, mapa restaurado | 8 | 800 ns sequenciais |
| Bell com auxiliares limpos | 5 | 500 ns sequenciais ou 300 ns em três camadas |
| Coupler direto | 1 | 300 ns de configuração + 100 ns CX |

Os tempos da tabela abrangem apenas CX e configuração, não são latência total nem medições; a paralelização exige suporte do perfil e ausência de conflitos. H, alocação, medição, descarte e demais custos precisam ser contabilizados no plano. O último caso pode ou não vencer conforme o objetivo, informação disponível, condições físicas e paralelismo. Benchmarks comparam procedimentos de mesma equivalência e condições iniciais/finais. Se o contrato obrigar mapa restaurado, não se compara como equivalente uma execução com mapa livre sem comprovar a correspondência de saídas e eventos.

### 7.2 Contrato de Síntese (*Synthesis Contract*)

Na QF-HDL, um **Contrato de Síntese** (*Synthesis Contract*) é a especificação declarativa que estabelece as restrições obrigatórias e os objetivos de otimização a serem considerados pelo compilador na implementação de um módulo sobre uma arquitetura-alvo. É um conceito definido nesta proposta, inspirado na especificação de garantias e na compilação orientada por restrições, e não uma denominação universalmente padronizada na computação quântica. Distingue-se do *Design by Contract* convencional, centrado em pré-condições, pós-condições e invariantes de componentes de software. O bloco `deploy` associa o módulo à malha e expressa seu Contrato de Síntese, incluindo, quando necessário, diretrizes de posicionamento (`place`). Um rótulo declarado com `@port(nome)` exporta uma identidade estável da alocação para implantação; não clona nem torna o qubit público durante a execução. `place` fixa o sítio inicial no instante da alocação e só aceita rótulos exportados, com índice constante para vetores. Nomes locais podem mudar sem romper a implantação. Rótulos devem ser únicos por módulo; índices, sítios e sobreposição de reservas são verificados após elaboração. Não fixa o sítio final implicitamente; quando exigido, o contrato deverá declarar `require preserve_layout;` (métrica booleana que compara os mapas inicial e final das identidades relevantes antes do descarte). O contrato delimita o espaço de soluções admissíveis e orienta a escolha entre elas, sem prescrever cada operação de roteamento.

~~~qfhdl
deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
~~~

Os requisitos expressos por `require` estabelecem restrições obrigatórias (*hard constraints*) que todo plano aceito deve satisfazer. As preferências expressas por `prefer minimize` definem objetivos de otimização, avaliados em ordem lexicográfica: o primeiro objetivo prevalece; os seguintes servem para desempate. Se faltarem informações para verificar uma restrição obrigatória, o compilador deverá emitir um diagnóstico e marcar o resultado como inconclusivo, sem presumir conformidade nem autorizá-lo como plano verificado para esse contrato de síntese. No exemplo, o cumprimento do limite de 2 µs depende também dos custos de preparação e encerramento e da possibilidade de realizar as medições em paralelo; o compilador não poderá presumir esses dados. A métrica `qubits` corresponde ao pico de sítios ocupados, incluindo recursos auxiliares; `latency` representa a duração total prevista do caminho crítico, incluindo preparação, operações, comunicação e medição quando aplicáveis. `two_qubit_gates` contabiliza portas nativas de dois qubits após decomposição. Uma solução heurística viável não prova otimalidade global, e a ausência de solução heurística não prova inviabilidade. Para casos pequenos, será utilizada busca exata como referência; posteriormente, poderá ser explorada a fronteira de Pareto. A lexicografia exata permanece no núcleo. Como extensão experimental, uma tolerância explícita poderá admitir candidatos até ε acima do ótimo comprovado da métrica primária, antes de minimizar a próxima. Para latência, com ótimo L* e ε percentual, a faixa seria L ≤ (1+ε)L*. Na ausência de prova de ótimo a referência deve ser identificada como melhor valor encontrado e não se promete faixa em relação ao ótimo global; não usar comparação par-a-par não transitiva. Nenhuma tolerância relaxa `require`. A sintaxe da tolerância fica fora do núcleo até validação.

A função de custo pode incluir número de portas, profundidade, pico de recursos, latência e risco. Sob hipótese de falhas independentes, Σ_i -log(1-e_i) é uma métrica indireta (*proxy*) de risco, equivalente ao negativo do logaritmo da probabilidade de nenhuma falha sob esse modelo; não corresponde automaticamente à fidelidade observada e não contempla, por si só, correlações entre erros.

**Revisão 4 — métricas normativas.** As métricas de contrato são `qubits`, `latency`, `two_qubit_gates`, `depth` (camadas de operações quânticas com durações unitárias), `risk`, `preserve_layout`, `gates` (todas as portas nativas) e `swaps` (SWAPs inseridos pelo roteamento); outra métrica em `require` ou `prefer` é o erro E4004. `risk` é Σ −ln(1 − eᵢ) sobre todas as operações do plano, sendo eᵢ a probabilidade de erro declarada com `error` na malha para a capacidade da operação; operações em ambos os ramos de um `if` contam, por conservadorismo; se alguma capacidade usada não tem taxa declarada, `risk` é desconhecida (revisão 7) e `require risk …` produz W4002, como `latency`. Se falta alguma `duration`, o escalonamento usa passos unitários e `latency` é desconhecida: `require latency …` produz W4002 (inconclusivo) e `prefer minimize latency` ordena valores desconhecidos por último. Depois dos objetivos do contrato, o desempate usa, nesta ordem, `two_qubit_gates`, `latency`, `depth`, `qubits` e `risk`; persistindo empate, vence o menor identificador de candidato, de modo que o resultado é determinístico e reprodutível. Candidatos idênticos em todos os objetivos são relatados como equivalentes.

**Revisão 7 — métricas verificáveis.** (a) `qubits` é o maior número de sítios que guardam estado ao mesmo tempo, auxiliares incluídos. Um sítio guarda estado do primeiro uso (ou do início, se recebe um qubit no mapa inicial) até o último uso (ou até o fim, se termina com um qubit e esse uso não é `discard`); reconfigurar um acoplador não é uso, e os sítios tocados dentro de um `if` são usados na posição do `if`. A medida é conservadora: um sítio conta entre dois usos mesmo que guarde |0⟩ nesse intervalo, como os sítios intermediários de um SWAP com restauração do mapa. (b) Até a revisão 6, `risk` somava apenas as operações com taxa declarada e listava as demais nas premissas; um plano podia satisfazer `require risk` sem contar a porta mais ruidosa. A regra acima substitui essa. (c) `swaps` conta os SWAP inseridos pelo roteamento, antes da decomposição nativa e da simplificação local; o compilador a conhece, mas ela não pode ser recontada a partir do plano físico (§7.4).

**Revisão 5 — ociosidade (proposta).** `risk` soma apenas as operações com `error` declarado: um qubit que espera ocioso não acrescenta risco, por mais longa que seja a espera. Assim, um plano com menos portas e esperas mais longas pode parecer menos arriscado do que é; `risk` e `latency` devem ser lidos juntos e nenhum dos dois é estimativa de fidelidade. Propõe-se, para uma revisão futura, declarar na malha um modelo de decoerência por sítio (por exemplo, T₁ e T₂, ou uma taxa por unidade de tempo) e somar a cada intervalo ocioso τ do escalonamento o termo −ln(1 − p(τ)), com p(τ) dado pelo modelo declarado (por exemplo, p(τ) = 1 − e^(−τ/T) num modelo exponencial simples). Nenhuma sintaxe foi adotada e a implementação não calcula esse termo.

### 7.3 Reconfiguração transacional e bitstream

Preparar, verificar reservas, efetivar no ponto permitido, registrar evento e atualizar versão da topologia. Em caso de falha física, não se deve presumir a possibilidade de restaurar o estado quântico (*rollback*); pontos de restauração (*checkpoints*) são recursos internos do simulador. O arquivo QFC de configuração inclui hash do código-fonte, da IR e do perfil, versão, planos e escalonamentos, mapas inicial/final, capacidades, estimativas, nível de verificação, semente pseudoaleatória (*seed*) e limites de recursos. Usar JSON legível para apresentação e JCS (RFC 8785 [R57]) para bytes canônicos UTF-8 antes de SHA-256; definir versão de schema, domínio do hash, normalização de unidades, ordem semântica de arrays e campo de hash excluído do próprio cálculo. Rejeitar chaves duplicadas, NaN, infinito e valores fora do domínio numérico interoperável; usar strings decimais com esquema para inteiros de alta precisão. O hash da fonte considera bytes UTF-8 exatos. Binário opcional. Não é bitstream que transforma FPGA clássica em computador quântico.

**Revisão 4 — formato QFC normativo (`qf.qfc.v1`).** O documento é um objeto JSON com as seções `tool`, `source` (nome, SHA-256 dos bytes UTF-8 exatos e tamanho), `deploy`, `fabric` (definição e hash), `ir`, `options`, `units`, `plan`, `quality`, `lower_bounds`, `exploration`, `objectives`, `verification`, `schema` e `hash`. Tempos são inteiros em picossegundos. O membro `hash` registra algoritmo (`sha-256`), canonicalização (`rfc8785`), domínio, membros excluídos e valor; o valor é SHA-256 dos bytes ASCII `qf.qfc.v1`, seguidos de um byte 0x00 e dos bytes JCS do documento sem o membro `hash`. A separação de domínio impede que o mesmo hash valide outro tipo de documento. A leitura rejeita chaves duplicadas e esquemas desconhecidos antes de qualquer comparação. **Reprodução:** dado o QFC e a fonte, reconstruir o plano e comparar as seções pela forma canônica (não por texto), relatando cada seção divergente; um QFC só é emitido quando o veredito do verificador não é refutação. O QFC registra a evidência de uma compilação; não substitui calibração nem caracterização de hardware.

### 7.4 Adaptive Synthesis Engine e análise ciente de estado

**Proposta.** O Adaptive Synthesis Engine (ASE) integra seleção de estratégias, planejamento e verificação, sem depender de LLM. Seu componente de *State-Aware Quantum Synthesis* analisa propriedades conservadoras: Zero (estado puro |0⟩ e, portanto, separado do resto), One, valores de base conhecidos, Unknown e fatos de independência comprovados. A falta de prova significa Unknown. Estados emaranhados não podem ser copiados nem substituídos por valores locais. Fatos podem ser inferidos por alocação, reset ideal, portas com regras verificadas e medição condicionada ao resultado; junções de controle retêm apenas fatos comuns a todos os caminhos viáveis. Ruído, operações opacas e efeitos desconhecidos invalidam fatos quando necessário; em hardware real, reset operacional não garante pureza perfeita.

Para movimentar uma identidade arbitrária para um sítio auxiliar comprovadamente limpo, CX(src,dst) seguido de CX(dst,src) realiza transferência e devolve src a zero, inclusive se src estiver emaranhado com referência externa. Não equivale a SWAP em entradas arbitrárias do destino. A verificação deve carregar a pré-condição e preservar correlações; se o destino for Unknown, descartar a alternativa ou exigir prova adicional.

Pipeline: (1) elaborar módulo e contrato; (2) obter fatos certificados e recursos; (3) enumerar alternativas legais (direta, SWAP, ponte, movimento, reconfiguração, teleportação); (4) escalonar e avaliar custos com modelo identificado; (5) filtrar restrições obrigatórias; (6) ordenar soluções válidas; (7) verificar equivalência, mapas, disponibilidade e testemunhas de pré-condições; (8) emitir evidências e diagnósticos. Heurísticas não podem promover candidatos não verificados a VerifiedPlan.

O núcleo inicial limita-se a provas simples sobre estado zero e circuitos ideais. Análise mais rica, rede e otimizações dependentes de ruído são pesquisa posterior. O nome ASE designa a arquitetura proposta, não alegação de pioneirismo. **Estado na revisão 4:** a implementação de referência realiza um subconjunto — estratégias direta, SWAP, SWAP com restauração do mapa, ponte, transferência limpa por sítios comprovadamente em zero e reconfiguração de acopladores; movimentação física e teleportação ainda não são sintetizadas. Os posicionamentos iniciais são enumerados exaustivamente até 5 040 por política (acima disso, a exploração é declarada não exaustiva) e cada candidato é escalonado e avaliado; o plano escolhido é rechecado por um verificador independente (mapas, natividade, conectividade, posicionamento, contagens, tempo, escalonamento, requisitos avaliados sobre métricas recalculadas e verificação numérica de equivalência por enumeração de todos os ramos sobre o estado de Choi, dentro dos limites de recursos e da tolerância declarados). Só o plano escolhido é verificado; os demais candidatos são avaliados, não verificados.

**Revisão 5 — limites do verificador.** A verificação numérica de equivalência simula um registro com todos os sítios do plano (ou todos os qubits lógicos, o que for maior) mais uma referência por qubit de entrada. Os limites padrão são 20 qubits nesse registro e 4 096 ramos de medição; acima deles o veredito da equivalência é `inconclusive`, nunca `verified`. Na prática, uma malha de 10 sítios com 10 qubits de entrada já atinge o limite, de modo que instâncias médias do MQT Bench [R41] ficam fora da verificação por enumeração, e o custo de memória cresce exponencialmente com o registro. Para H2, propõe-se: (i) verificar instâncias pequenas por enumeração, como hoje; (ii) usar MQT QCEC [R42] como verificador externo nas maiores, com rótulo próprio que identifique o método; (iii) estudar verificação composicional por segmentos roteados. Resultados acima do limite são relatados como não verificados, sem exclusão do conjunto de avaliação.

**Revisão 7 — independência do verificador e exportação.** (a) O verificador recalcula, a partir do plano físico e da malha e sem reutilizar o código de roteamento, escalonamento ou métricas do compilador, todas as métricas que um contrato pode citar exceto `swaps` — `qubits`, `latency`, `two_qubit_gates`, `depth`, `risk`, `preserve_layout` e `gates` —, compara cada uma com a alegação do plano (divergência é `failed`) e avalia os requisitos somente sobre os valores recalculados. `swaps` é desconhecida para o verificador, porque os SWAP do roteamento não se distinguem dos SWAP do programa e nem sempre sobrevivem à decomposição nativa e à simplificação; `require swaps …` resulta, portanto, em `inconclusive`. (b) A equivalência é uma verificação numérica em ponto flutuante de dupla precisão (FP64): para cada ramo, probabilidades e estados de Choi condicionais devem coincidir com tolerância absoluta de 10⁻⁹. Não é prova simbólica; acima dos limites de recursos, o resultado é `inconclusive`. (c) A exportação OpenQASM 3 de um plano físico depende do veredito do verificador: um plano `failed` não é exportado; um plano `inconclusive` é exportado marcado como não verificado, no texto e no relatório de tradução; um plano `verified` traz o veredito em comentário. A exportação do circuito lógico não envolve plano nem verificador.

## 8. Emaranhamento, teleportação e redes

### 8.1 Emaranhamento como recurso

Um estado emaranhado não pode ser escrito como uma combinação convexa de estados produto em relação à partição considerada. CX nem sempre emaranha e uma aresta de topologia não é correlação quântica. Medir o estado de Bell somente na base Z não comprova emaranhamento: uma mistura clássica equiprovável de |00⟩ e |11⟩ tem a mesma distribuição. Medições nas bases X e Y e testemunhas de emaranhamento podem distinguir esses casos, sob pressupostos explícitos e com tratamento adequado das incertezas estatísticas. A desigualdade CHSH (Clauser–Horne–Shimony–Holt) é uma possibilidade de extensão experimental.

A linguagem prevê formas para criar circuitos de emaranhamento, reservar pares produzidos por protocolos e analisar estados. Não promete decidir emaranhamento geral pela análise sintática.

### 8.2 Teleportação passo a passo

A proposta de Bennett et al. [R39] transfere estado usando par compartilhado e dois bits clássicos. A seguir, apresenta-se a realização intramódulo do protocolo na sintaxe da v0.1, aceita pela implementação de referência (revisão 6), com par preparado localmente; não demonstra distribuição remota de emaranhamento:

~~~qfhdl
module Teleport(in qubit src) -> qubit {
    qubit a, b;
    h a; cx a, b;
    cx src, a; h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    discard src;
    discard a;
    return b;
}
~~~

Desde a revisão 6, um módulo com resultado é chamado como qualquer outro, e `let` vincula o resultado. Cada chamada consome o argumento `in` e entrega ao chamador um qubit que passa a lhe pertencer:

~~~qfhdl
// Dois saltos: cada chamada consome o argumento e devolve um qubit novo.
module Relay(in qubit msg) -> qubit {
    let hop = Teleport(msg);
    let far = Teleport(hop);
    return far;
}
~~~

Usar `msg` ou `hop` depois da chamada é E1001, e deixar `far` sem liberação seria E1005. As chamadas são expandidas na elaboração, então `Relay` compila para duas cópias do protocolo. Em `Teleport`, o retorno transfere a única capacidade de saída; a referência de entrada e a extremidade local do par emaranhado são consumidas. O teste forte exige preservar emaranhamento de src com um sistema externo, não apenas transportar |0⟩ ou |1⟩.

**Revisão 5 — composição.** Na implementação de referência, `Teleport` é verificado como módulo de topo, mas não pode ser chamado de outro módulo: o núcleo não tem sintaxe de vínculo para o resultado de uma chamada nem de instanciação de genéricos, e a chamada é rejeitada com E1018 (§6.2). Fechar essa lacuna, com vínculo linear do resultado e consumo do argumento `in`, era a prioridade da próxima revisão da linguagem; a revisão 6 a fecha (§11).

### 8.3 Protocolo declarativo futuro

~~~qfhdl
// experimental: sintaxe de pesquisa, não núcleo 0.1
module RemoteTransfer(in qubit src) -> TransferResult {
    let pair = reserve bell_pair(from: Alice, to: Bob);
    return teleport(move src, using: move pair);
}
deploy RemoteTransfer on DistributedFabric {
    require classical_channel;
    require entanglement_service;
    prefer minimize expected_latency;
}
~~~

O tipo `pair` representa uma referência linear às duas extremidades (*endpoints*) caracterizados pelo serviço de criação, com validade e qualidade. A reserva pode falhar ou expirar. O tipo proposto `TransferResult` representa sucesso ou falha e os recursos ainda disponíveis. A reserva deve ser confirmada antes de consumir o estado de entrada; a expiração do prazo (*timeout*) será tratada explicitamente. Em caso de falha após a medição de entrada, o estado original não pode ser simplesmente devolvido. A correção depende do envio de dois bits clássicos. Antes disso o receptor não recupera deterministicamente a mensagem; não há comunicação instantânea ou clonagem.

No modelo simplificado de tentativas independentes e identicamente distribuídas (i.i.d.) com probabilidade p por tentativa, a média de tentativas é 1/p. O perfil realista considera fila, reservas, perda, coerência, multiplexação e timeout. Custos devem separar taxa de sucesso, fidelidade condicional e duração.

**Hipótese:** planejar pares, canais clássicos, portas locais e topologia na mesma implantação pode reduzir espera em algumas famílias. NetQASM e Qoala oferecem precedentes; comparar limitações e desempenho, não alegar originalidade isolada.

**Teste:** seis estados ±X/±Y/±Z; quatro ramos de medida; referência emaranhada; interrupção clássica; perda e fidelidade; uso após consumo deve falhar.

## 9. Correção de erros e perfis físicos

Um qubit lógico distribui informação em subespaço protegido, sem clonar estado arbitrário. Medições de síndrome e correções são parte do plano.

~~~qfhdl
// experimental: extensão futura
protected module Memory<const D: uint>() {
    logical<Surface<D>> q;
    protect q for 100 cycles;
    let s = syndrome q;
    decode s using mwpm;
    return logical_measure q;
}
~~~

A implementação deve declarar código, distância quando definida, estabilizadores, ancillas, operações físicas, escalonamento e decodificador. Não modelar QEC como redução arbitrária de taxa de erro. Um perfil bosônico requer uma dimensão de simulação ou critério de truncamento explícito, e perfil fotônico necessita eventos de perda. Backends não suportados rejeitam tipos em vez de convertê-los silenciosamente.

## 10. Tempo relacional: laboratório experimental independente

Esta frente permanece separada do núcleo, sem dependência para os marcos S0–S8; não constitui a hipótese principal de síntese.

Estado de história |Ψ⟩ = (1/√T) Σ_t |t⟩_C ⊗ U^t|ψ0⟩_S. Condicionar no estado do relógio t recupera U^t|ψ0⟩ se a probabilidade é não nula. Para ciclo finito com U^T|ψ0⟩=|ψ0⟩, a ação conjunta de deslocar o relógio e aplicar U pode deixar o estado invariante. Isso não demonstra solução de qualquer Hamiltoniano global.

~~~qfhdl
// experimental: extensão exclusiva do simulador
experiment InternalClock {
    clock c: qubit;
    system s: qubit;
    history Bell on [c, s];
    inspect conditional(s | c == 0);
    inspect conditional(s | c == 1);
}
~~~

A instrução `inspect` é uma análise matemática, não medida disponível instantaneamente em hardware. Experimentos devem distinguir relógio ideal, finito e ruidoso, fidelidade condicional e resíduo da restrição. O clock clássico do simulador continua existente.

---

# Parte III — Engenharia do compilador e integração com IA

## 11. Gramática preliminar

A EBNF (*Extended Backus–Naur Form*) descreve o núcleo proposto, sem extensões de protocolos, QEC e relógios. Nesta revisão um reconhecedor sintático Python lê diretamente a gramática e valida os exemplos nucleares (Apêndice C). Não é o compilador Rust nem valida símbolos, tipos, aridade, linearidade, unidades ou viabilidade. Arquivos completos exigem uma única declaração de versão no início; fragmentos didáticos podem ser combinados quando suas declarações e dependências forem compatíveis. Cada implantação alternativa deve ser tratada como caso independente.

~~~ebnf
file        = version , { decl } ;
version     = "qfhdl" , decimal , ";" ;
decl        = module | unitary | fabric | deploy ;
module      = "module" , id , [ generic ] , "(" , [ params ] , ")" ,
              [ "->" , type ] , block ;
unitary     = "unitary" , id , "(" , [ params ] , ")" , block ;
generic     = "<" , const_param , { "," , const_param } , ">" ;
const_param = "const" , id , ":" , "uint" ;
generic_arg = integer | id ;
generic_args = "<" , generic_arg , { "," , generic_arg } , ">" ;
params      = param , { "," , param } ;
param       = [ "in" | "inout" ] , type , id ;
type        = ("qubit" | "bit" | "uint" | "bool") ,
              [ "[" , expr , "]" ] ;
block       = "{" , { stmt } , "}" ;
stmt        = qdecl | let | gate | call | cond | loop | par | ret | discard ;
qdecl       = "qubit" , var , { "," , var } , ";" ;
var         = id , [ "[" , expr , "]" ] , [ "@" , "port" , "(" , id , ")" ] ;
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
gate        = gate_name , [ "(" , expr , { "," , expr } , ")" ] ,
              operand , { "," , operand } , ";" ;
call        = [ "adjoint" ] , call_expr , ";" ;
call_expr   = id , [ generic_args ] , "(" , [ operands ] , ")" ;
cond        = "if" , expr , block , [ "else" , block ] ;
loop        = "for" , id , "in" , expr , ".." , expr , block ;
par         = "parallel" , block ;
ret         = "return" , operand , ";" ;
discard     = "discard" , operand , ";" ;
operands    = operand , { "," , operand } ;
operand     = indexed_id | "[" , operands , "]" ;
indexed_id  = id , [ "[" , expr , "]" ] ;
gate_name   = "h" | "x" | "y" | "z" | "s" | "t" | "rx" | "ry" |
              "rz" | "cx" | "cz" | "swap" | "reset" ;
fabric      = "fabric" , id , "{" , { fabric_item } , "}" ;
fabric_item = "sites" , integer , ";"
            | "connect" , integer , "<->" , integer , ";"
            | "native" , "{" , names , "}" , ";"
            | "switchable" , integer , "<->" , integer ,
              "initially" , ("on" | "off") , ";"
            | "duration" , name , "=" , time_lit , ";"
            | "error" , name , "=" , number , ";" ;
names       = name , { "," , name } ;
deploy      = "deploy" , id , [ generic_args ] , "on" , id , "{" , { rule } , "}" ;
rule        = "place" , indexed_id , "at" , integer , ";"
            | "require" , expr , ";"
            | "prefer" , "minimize" , id , ";" ;
expr        = disjunction ;
disjunction = conjunction , { "||" , conjunction } ;
conjunction = comparison , { "&&" , comparison } ;
comparison  = additive , [ ("==" | "!=" | "<=" | ">=" | "<" | ">") , additive ] ;
additive    = product , { ("+" | "-") , product } ;
product     = unary , { ("*" | "/") , unary } ;
unary       = ("-" | "!") , unary | primary ;
primary     = time_lit | number | "pi" | "true" | "false" |
              indexed_id | "(" , expr , ")" ;
time_lit    = number , time_unit ;
id          = /[A-Za-z_][A-Za-z0-9_]*/ ;
name        = /[A-Za-z_][A-Za-z0-9_]*/ ;
integer     = /[0-9]+/ ;
decimal     = /[0-9]+\.[0-9]+/ ;
number      = /[0-9]+(?:\.[0-9]+)?/ ;
time_unit   = /(?:ns|us|ms|s)(?![A-Za-z0-9_])/ ;
~~~

Lexemas entre barras são expressões regulares; identificadores ASCII são sensíveis a maiúsculas e minúsculas e excluem palavras reservadas da gramática. `name` também permite nomes reservados de capacidades; espaços, quebras de linha e comentários C/C++ (// ou /* */) são ignorados. `1..N` é intervalo, não decimal. Os operadores de comparação não encadeiam; precedência decrescente: parênteses/primários, unários, multiplicação/divisão, adição/subtração, comparação, &&, ||; os operadores lógicos são de curto-circuito. A análise semântica define tipos e dimensões, unidade de tempo e aridade das portas (a lista sintática não autoriza portas ausentes do conjunto conhecido). Versão textual deve ser 0.1 no núcleo; isso é verificação semântica. Parâmetros genéricos são constantes uint; argumentos de implantação devem resolver para constantes inteiras não negativas dentro dos limites, e índices de vetor devem ser elaboráveis estaticamente. O perfil define capacidades disponíveis.

`let` cria vínculo imutável; atribuição clássica mutável e portas parametrizadas definidas pelo usuário ficam fora do núcleo inicial. O retorno admite um identificador ou uma lista ordenada de operandos; o tipo do resultado deve ser compatível. A medição produz resultado clássico sem consumir a referência a qubit, inclusive quando usada com vetores. Descarte é explícito; não existe `return measure` no núcleo (revisões 3 e 4). O retorno de qubit transfere propriedade; ancillas remanescentes devem ser encerradas explicitamente. `in` transfere propriedade ao módulo chamado e `inout` fornece acesso exclusivo com devolução. `for` exige limites resolvidos na elaboração. `place` usa rótulos exportados, nunca nomes locais privados. A gramática e o reconhecedor nasceram como protótipos de referência para S0. **Revisão 6:** precedência, diagnósticos e regras semânticas estão consolidados nas decisões normativas abaixo (revisões 4 e 6) e no catálogo do §6.2, e o parser Rust é comparado continuamente ao reconhecedor (Apêndice C.1); as regras de tipagem ainda não têm formalização (§6.2).

**Revisão 4 — decisões normativas.** (a) **Malha:** `error name = p;` declara a probabilidade de erro da capacidade `name`, com 0 ≤ p < 1 (fora disso, E2003); só alimenta a métrica `risk` (§7.2) e não altera a simulação ideal. (b) **Tempo:** literais de tempo são convertidos exatamente para picossegundos inteiros (`us` denota µs); um valor que não seja número inteiro de picossegundos é E0003. Isso mantém o QFC livre de ponto flutuante binário. (c) **Nomes de portas são reservados:** `h`, `x`, `cx` etc. não podem nomear variáveis; a gramática distingue porta de chamada pelo conjunto reservado e o diagnóstico E0001 indica o nome reservado. (d) **Vetores de bits:** uma referência `m` a `bit[N]` em expressão é lida como inteiro sem sinal *little-endian* — o elemento 0 é o bit menos significativo —, de modo que `if m == 2` testa `m[1] = 1 ∧ m[0] = 0`; para um único bit, usar `m[i]`. (e) **`parallel`:** instruções do bloco devem atuar sobre qubits disjuntos (E1006). (f) **Chamadas:** chamadas são expandidas na elaboração; recursão é E1007, e chamar módulo genérico ou com resultado era E1018 enquanto não havia sintaxe de instanciação (substituída pela revisão 6, abaixo). (g) **Versão:** a declaração `qfhdl 0.1;` é única e inicial (E0005); outro número é E1016. Na revisão 4, o parser Rust é comparado continuamente ao reconhecedor do Apêndice C (Apêndice C.1).

**Revisão 6 — chamadas com resultado e instanciação genérica.** (a) **Vínculo do resultado:** `let r = M(args);` chama um módulo que declara tipo de resultado e vincula o valor devolvido. É a única forma de chamada admitida em `let`, sem `adjoint`, pois blocos `unitary` não devolvem valor; vincular chamada que não devolve nada é E1014. (b) **Propriedade do resultado:** um resultado `qubit` é uma nova referência pertencente ao escopo que o recebe. Deve ser liberado com `discard` ou transferido com `return` (do contrário, E1005), mesmo quando o módulo chamado devolve o próprio qubit recebido por `in`; nesse caso, o nome anterior do chamador é consumido e usá-lo é E1001. Chamar como instrução um módulo com resultado `qubit` descarta o resultado e é E1005; um resultado `bit` é vínculo clássico imutável e pode ser ignorado. (c) **Instanciação genérica:** `M<3>(q);` e `let r = M<N, 2>(q);` instanciam as constantes genéricas de `M` na ordem de declaração. Os argumentos são literais inteiros ou nomes de constantes do escopo do chamador; sua quantidade é verificada (E1015) e não há inferência a partir do tamanho dos argumentos. Tamanhos de parâmetros e o tipo do resultado são avaliados com as constantes instanciadas. (d) **Sintaxe:** depois de `let x =`, um identificador seguido de `(`, ou de argumentos genéricos e `(`, inicia uma chamada; qualquer outra coisa é expressão. A escolha não é ambígua porque expressões não contêm chamadas e comparações não se encadeiam, de modo que `let c = n < 3;` continua sendo comparação. (e) **E1018** passa a cobrir apenas parâmetros clássicos sem fonte de valores: os de módulo de nível superior e os de blocos `unitary`.

**Revisão 7 — limite de elaboração.** A elaboração desenrola `for` e expande chamadas, de modo que seu custo não é limitado pelo tamanho do texto: dois laços aninhados com intervalos de 10⁵ descrevem 10¹⁰ passos. Por isso, ela para com E1020 depois de 1 048 576 passos — instruções elaboradas, iterações de laço e operações emitidas —, limite muito acima de todos os exemplos e lições. O limite protege o verificador sintático, o servidor de linguagem e o servidor MCP, que recebem código de terceiros. Com o limite de 4 096 elementos por arranjo (E1010) e a proibição de recursão (E1007), garante que a elaboração termina.

## 12. Motor Rust e arquitetura de compilação

~~~mermaid
flowchart TD
 A[QF-HDL fonte] --> B[AST e elaborador]
 B --> C[QF-IR semântico linear]
 C --> D[Otimização verificada]
 F[Malha e perfil] --> E[Síntese de implantação]
 D --> E
 E --> G[Plano escalonado]
 G --> V[Verificador independente]
 V --> H[Simulador]
 V --> I[Exportação]
 V --> J[Custos e evidência]
~~~

Cada estágio deverá produzir uma representação versionada. A CLI, a interface gráfica prevista (Studio), o servidor do Language Server Protocol (LSP) e o MCP utilizarão a mesma API. Não há um caminho de compilação menos rigoroso para IA.

### 12.1 Estrutura do workspace Rust

~~~text
q-fabric/
  crates/
    qf-syntax/       lexer, parser, AST e spans
    qf-semantics/    tipos, efeitos, símbolos, linearidade
    qf-ir/           SSA e verificador
    qf-fabric/       perfis, topologia e transições
    qf-compile/      lowering, passes, ASE, roteamento, escalonamento
    qf-sim/          statevector e backends
    qf-protocol/     recursos e protocolos de rede
    qf-verify/       equivalência e evidências
    qf-interop/      OpenQASM e QIR por perfil
    qf-experiment/   execução científica reproduzível
    qf-mcp/          servidor MCP embutido
    qf-cli/          check, build, run, explain
  profiles/
  examples/
  benchmarks/
  tests/
  docs/
~~~

**Estado na revisão 4.** O workspace da implementação de referência contém `qf-syntax`, `qf-semantics`, `qf-ir`, `qf-fabric`, `qf-compile`, `qf-sim`, `qf-verify`, `qf-qfc` (JCS e selagem do QFC), `qf-interop` (OpenQASM 3), `qf-api` (fachada única e versionada), `qf-cli`, `qf-mcp` e `qf-lsp`, além do QF Studio (aplicativo desktop sobre a mesma API). `qf-protocol` e `qf-experiment` ainda não existem. Os crates do núcleo não dependem de rede, sistema de arquivos ou interface e compilam também para WebAssembly, condição para uma futura versão web.

Utilizar tipos enumerados (enums) tratados exaustivamente, tipos próprios (*newtypes*) para identificadores, operações aritméticas de índices com verificação de limites, erros tipados e ausência de blocos `unsafe` no código do núcleo inicial. Dependências candidatas: num-complex, serde, rayon, rmcp. Fixar versões e licenças ao implementar. Escolher um parser pequeno após avaliar diagnósticos e manutenção.

~~~rust
pub trait Backend {
    fn capabilities(&self) -> Capabilities;
    fn execute(
        &mut self,
        plan: &VerifiedPlan,
        budget: &RunBudget,
        seed: u64,
    ) -> Result<RunResult, EngineError>;
}
~~~

O tipo `VerifiedPlan` terá construtor restrito ao verificador. Essa barreira ajuda a impor invariantes sem constituir prova do sistema completo. As referências proprietárias a qubits em Rust não deverão implementar os traits `Copy` ou `Clone`; isso não impede cópias internas legítimas de dados clássicos do simulador, como snapshots. Ainda será necessário verificar a propriedade durante análise sintática, redução para a IR (*lowering*) e execução.

### 12.2 Backends e eficiência real

| Backend | Vantagem | Limite |
|---|---|---|
| Vetor de estado (*statevector*) em CPU | Referência para estados puros e conjunto universal de portas; medidas podem ser simuladas por trajetórias condicionadas. | Memória O(2^n); portas de aridade fixa geralmente O(2^n) por aplicação. |
| Matriz densidade | Canais mistos exatos para pequenas instâncias. | O(4^n). |
| Trajetórias quânticas | Canais ruidosos por amostragem. | Erro estatístico. |
| Estabilizadores | Escala elevada para Clifford/QEC apropriada. | Não universal sem extensão. |
| Redes tensoriais | Benefício em estruturas favoráveis. | Contração pode ter custo exponencial. |
| GPU | Paralelismo e acesso vetorial. | VRAM e transferência; não elimina complexidade. |
| FPGA convencional | Aceleração potencial de cálculos específicos. | Não implementa qubits físicos. |

Com complexos FP64 de 16 bytes, 24, 26, 28 e 30 qubits exigem respectivamente 256 MiB, 1 GiB, 4 GiB e 16 GiB apenas para o statevector. Uma matriz densidade de 14 qubits já requer 4 GiB. Em uma configuração de referência, como um notebook com GPU NVIDIA RTX 3050 com VRAM nominal de 6 GB (unidade comercial, distinta de GiB), 28 qubits ocupam 4 GiB somente para o vetor de estado, sem garantia de execução. A primeira versão prioriza CPU e limites de memória; o suporte posterior à GPU requer benchmarks e infraestrutura próprios.

### 12.3 Planejamento

Construir um grafo acíclico dirigido (DAG) com dependências e reservas. Para cada região de execução acíclica, o escalonamento deverá respeitar qubits, acopladores, zonas, canais clássicos, latências e recursos compartilhados. O fluxo de controle entre regiões deverá preservar as condições e os efeitos. Primeira implementação: busca em largura (BFS) para caminhos, mapeamento e escalonamento por lista (*list scheduling*) determinísticos; depois, busca local, solucionadores de restrições e otimização de topologias. Portas em subsistemas distintos podem comutar idealmente, porém o hardware pode compartilhar linhas ou apresentar crosstalk.

### 12.4 Evidência de compilação

Cada plano identifica alterações inseridas, mapeamento final, restrições satisfeitas, parâmetros de modelo, nível de verificação e qualidade da solução: otimalidade comprovada, solução viável (eventualmente obtida por heurística), resultado inconclusivo — inclusive por timeout — ou inviabilidade comprovada. Nunca chamar solução não encontrada por heurística de prova de inviabilidade. O relatório distingue estimativa de medida e não atribui fidelidade de hardware a um simulador ideal.

**Revisão 4 — rótulos estáveis.** A API e o QFC usam: `optimal` (com métrica, valor e **escopo** da prova, por exemplo o limite inferior de uma porta nativa de dois qubits por CX/CZ lógica na síntese porta a porta — ótimo no escopo declarado, não ótimo global), `best_found` (melhor valor encontrado, com indicação de exploração exaustiva ou não), `inconclusive` (restrições não decididas, W4002), `proven_infeasible` (com razões) e `no_plan_found` (E4006, explicitamente não é prova). O veredito do verificador é separado da qualidade: `verified`, `failed` ou `inconclusive`.

## 13. MCP interno: tornar o motor nativamente acessível à IA

O Model Context Protocol (MCP) e seu SDK oficial para Rust, `rmcp` [R40] fornecem base para ferramentas, recursos e prompts. A revisão 2026-07-28 do protocolo foi publicada como estável; o anúncio de lançamento registrou suporte beta do SDK Rust [R58]. Fixar a versão concreta do SDK e verificar seu estágio e interoperabilidade antes de implementar; não inferir estado atual do SDK a partir do anúncio histórico. Fixar uma versão compatível e negociar capacidades; não pressupor interoperabilidade com todos os clientes.

~~~mermaid
flowchart LR
  A[Agente ou IDE] --> B[MCP integrado]
  B --> C[API tipada]
  C --> D[Compilador e verificador]
  C --> E[Simulador]
~~~

O MCP é opcional, não chamado pela semântica das portas. O motor deverá compilar sem IA, e o agente só utiliza ferramentas autorizadas que passam pela validação normal. Não substituir resultados por respostas conjecturais.

| Ferramenta MCP proposta | Entradas | Saída |
|---|---|---|
| qf_spec | versão e tópico | normas, exemplos e capacidades |
| qf_check | fonte, perfil | diagnósticos, intervalos de localização no código-fonte (*spans*) e efeitos |
| qf_compile | fonte, perfil, contratos de síntese, seed | plano, estimativas e validade |
| qf_explain | plano e operação | origem, decisão, custo |
| qf_simulate | plano, shots, seed, orçamento | histograma, metadados e estado do resultado |
| qf_verify | dois artefatos, modo, tolerância | equivalência/contraexemplo/inconclusivo |
| qf_compare | perfis, orçamento, plano | comparação sob modelo identificado |
| qf_protocol | nome e tipos de endpoints | template e pré-condições |
| qf_suggest_patch | diagnóstico e revisão | diff proposto sem alteração |
| qf_apply_patch | revisão esperada, diff aprovado | revisão ou conflito |

O MCP começa em S4; `qf_compile` e seus schemas de resultado são experimentais até S5, sem promessa de compatibilidade retrospectiva antes de congelamento. Versionar schemas e capacidades independentemente da versão do transporte. Primeiro release do MCP: `qf_spec`, `qf_check`, `qf_compile`, `qf_simulate` e `qf_explain`, com execução local limitada e sem modificação de arquivos-fonte. A futura ferramenta `qf_apply_patch` deverá exigir autorização, controle de revisão e validação; não será disponibilizada execução arbitrária de comandos de shell.

**Estado na revisão 4.** O servidor MCP da implementação de referência é local (stdio, JSON-RPC delimitado por linha) e foi escrito sobre a própria API, sem o SDK `rmcp`, para manter superfície e dependências pequenas enquanto o SDK estabiliza. Negocia as revisões 2025-11-25, 2025-06-18, 2025-03-26 e 2024-11-05 do protocolo; a revisão 2026-07-28 ainda não é anunciada. Expõe nove ferramentas somente leitura — `qfhdl_check`, `qfhdl_circuit`, `qfhdl_run`, `qfhdl_build`, `qfhdl_reproduce`, `qfhdl_explain`, `qfhdl_oracle`, `qfhdl_import_openqasm` e `qfhdl_export_openqasm` — e o recurso `qfhdl://diagnostics`. As ferramentas recebem o código-fonte como texto, nunca caminhos, o que elimina por construção travessia de diretórios e escrita em disco; resultados trazem dados estruturados versionados e uma cópia textual, e erros de ferramenta são sinalizados como tais. As ferramentas de patch da tabela permanecem futuras. O mesmo resultado é obtido pela CLI (`qf`), e o QFC produzido por qualquer das superfícies tem o mesmo hash.

Recursos conceituais: qf://spec/0.1, qf://profile/ideal-line3, qf://plan/<hash>, qf://diagnostics/<id>, qf://examples/bell. Prompts didáticos opcionais: explicar circuito, corrigir erro de linearidade, projetar alvo, comparar implantações.

Exemplo de resposta desejada, não resultado de execução:

~~~json
{
  "schema": "qf.check.v1",
  "status": "ok",
  "profile": "ideal-line3",
  "diagnostics": [],
  "effects": ["allocate", "unitary", "measure", "discard_or_reset"],
  "physical_timing": false,
  "verified": ["type_check", "linear_ownership"],
  "not_verified": ["hardware_fidelity", "global_optimality"]
}
~~~

Fluxo de autoria: consultar especificação → gerar fonte → checar → resolver diagnósticos → compilar → simular → verificar → documentar. O agente recebe explicações e dados estruturados. O compilador é a autoridade de semântica e o agente é assistente de autoria, não fonte de verdade.

**Segurança:** stdio local por padrão; HTTP opcional com autenticação e autorização, proteção de origem, limites e revisão de transporte. Validar esquemas de dados (schemas), identificadores, diretórios de projeto (roots) e caminhos; impedir travessia de diretórios (*path traversal*) e acesso fora da área autorizada por links simbólicos. Não executar shell arbitrário, não interpretar fonte como instrução ao agente, não revelar dados privados. Limitar qubits, RAM, shots, tempo e expansão. Cancelar trabalhos, registrar versão, seed e hashes sem segredos. A indisponibilidade do MCP não deverá impedir o uso da CLI.

---

# Parte IV — Programa científico

## 14. Hipóteses e avaliação comparativa

| Hipótese | Experimento | Critério falsificável |
|---|---|---|
| H1 — simplicidade | Tarefas equivalentes com Bell, GHZ, QFT, feedback e teleportação em QF-HDL, OpenQASM, QHDL/Q# quando viável. | Redução no esforço de edição e taxa de falhas; protocolo abaixo. |
| H2 — síntese adaptativa | ASE frente a SWAP, ponte, busca exata pequena, SABRE, Qiskit/TKET e compiladores DPQA quando compatíveis; ablação da análise de estados. | Menor latência ou custo modelado com equivalência, recursos iniciais/finais e orçamento comparáveis; sem violar restrições. |
| H3 — co-projeto | Algoritmo fixo e topologias diversas sob mesmo orçamento. | Configurações Pareto melhores, medindo esforço de compilação. |
| H4 — perfis QEC | Surface/color/qLDPC com ferramentas de referência e mesmo ruído. | Coerência de estimativas e calendários; medir erro lógico. |
| H5 — MCP | Tarefas equivalentes com e sem ferramentas MCP, mesmo modelo e orçamento. | Maior proporção de programas válidos segundo verificador independente; tentativas e tempo secundários. |
| H6 — tempo relacional | Estados de história de dimensões 2,4,8; comparar estados condicionais teóricos. | Fidelidade e resíduo corretos no modelo, com impacto de ruído documentado. |

Todas as hipóteses são propostas. Contar linhas sem bibliotecas e perfil poderia manipular resultado. Separar linhas do algoritmo, configuração, decisões manuais, correções, tempo de aprendizado, tempo de execução, memória e custo de circuito. Estudos com pessoas exigem protocolo e consentimento; iniciar com avaliação automatizada.

Métricas: profundidade, portas de dois qubits, pico de qubits/ancillas/pares, duração, espera, probabilidade de sucesso, fidelidade condicional, uso de memória, erro lógico por ciclo/operação, custo de compilação, usabilidade e taxa de código válido.

### 14.0 Protocolo experimental proposto para pré-registro

Os limiares abaixo são critérios iniciais de projeto, não resultados. Registrar o protocolo no AEGIS antes da coleta, após piloto independente usado apenas para estimar variância e tamanho da amostra; congelar benchmarks, versões, unidade de análise, seeds e orçamento de compilação. Não excluir timeouts ou diagnósticos inconclusivos. Separar casos algoritmicamente equivalentes de preparação de estado e unidades arbitrárias; fornecer aos baselines a mesma informação sobre ancillas e disponibilidade. Para cada tarefa, comparar distribuição de custos e proporção de planos válidos, com pares por instância e intervalos de confiança. Relatar falhas e overhead do verificador.

- H1: métrica primária, número de tokens de edição até o primeiro programa válido, incluindo implantação e bibliotecas específicas; alvo inicial de redução mediana de 15% e nenhuma queda significativa de validade. Contabilizar tempo e erros por categoria.
- H2: métrica primária, latência modelada total em conjuntos separados (estático, reconfigurável e distribuição); alvo inicial de redução mediana de 10% nos conjuntos em que o modelo tem custos completos, com equivalência verificada. Relatar taxa de sucesso em todas as instâncias, portas CX, profundidade, risco e tempo de compilação. Avaliar SWAP didático, ponte, SABRE, Qiskit e TKET em versões identificadas; para DPQA, OLSQ-DPQA/Enola/Bloqade conforme compatibilidade de capacidades. Não atribuir ganho aos casos que o comparador não suporta; apresentar separadamente. Comparar também ASE sem análise de estado e com análise, isolando contribuição.
- H5: métrica primária, proporção de tarefas válidas dentro de um orçamento fixo de tokens, chamadas e tempo; diferença-alvo de 10 pontos percentuais. Inicialmente 20 repetições por tarefa e condição, com sementes quando suportadas, ordem randomizada, modelo, versão, temperatura e ferramentas congelados. Modelo sem seed determinística exige registrar repetições independentes. Medir tempo e tentativas secundariamente; usar intervalos de confiança pareados ou reamostragem por tarefa, incluindo falhas.
- Os limiares e número de repetições devem ser confirmados pelo pré-registro antes de medir os conjuntos de avaliação. Resultado abaixo de um limiar não é sucesso; ausência de significância não comprova equivalência. Não foram executados benchmarks comparativos nesta revisão.

### 14.1 Suíte mínima de testes

MQT Bench [R41] fornece algoritmos e níveis de abstração; MQT QCEC [R42] tem abordagens complementares de equivalência; Stim [R43] oferece simulação de estabilizadores e formatos de detector. Interoperabilidade precisa de testes; não é assumida.

| Caso | Resultado ideal |
|---|---|
| HH, XX | Identidade. |
| H em zero | P(0)=P(1)=0,5. |
| Bell | P(00)=P(11)=0,5; correlação X também. |
| GHZ | 0^n, 1^n equiprováveis; coerência separadamente. |
| Teleportação | Fidelidade 1 e referência emaranhada preservada. |
| Roteamento line3 | Equivalência após mapa final. |
| Reset em Bell | Um qubit em zero, outro em I/2. |
| Feedback ideal | Resultado zero. |
| Ancilla | Limpa e não correlacionada ou diagnóstico/descarte explícito. |
| Topologia | Ações ausentes diagnosticadas. |
| MCP | CLI e MCP concordam; limites aplicados. |
| Relacional cíclico | Condicionais corretas e invariância no ciclo escolhido. |

Usar tolerâncias numéricas e intervalos estatísticos apropriados. Os resultados de repetições independentes (*shots*) não devem ser avaliados pela igualdade exata entre frequência observada e probabilidade teórica; devem ser utilizados critérios estatísticos definidos previamente. Para comparar desempenho, registrar hardware, versão, seed, threads, modelos de ruído, latências e parâmetros.

### 14.2 AEGIS Discovery

AEGIS Discovery é o laboratório de registro e reprodução experimental do projeto, concebido para preservar protocolos, artefatos e evidências. Cada experimento terá ID, hipótese, versão, modelo, seed, ambiente, dados brutos, código, protocolo, métrica, interpretação, limitação e estado PROPOSED/IMPLEMENTED/EXECUTED/VALIDATED/REPRODUCED/REJECTED. O estado REPRODUCED somente será atribuído após execução independente nos termos do protocolo definido. Não omitir resultados negativos.

## 15. Roadmap de desenvolvimento: complexidade progressiva

| Marco | Escopo | Critério de aceitação |
|---|---|---|
| S0 | Núcleo, exemplos, semântica e IR | Reconhecedor EBNF e casos positivos/negativos; prova de consistência semântica ainda pendente. |
| S1 | Núcleo Rust: vetor de estado, portas, medição e reset | Testes vetoriais, Bell e reset. |
| S2 | Frontend do compilador e linearidade | Suíte de casos válidos e inválidos e fuzzing limitado. |
| S3 | Malha ideal, linha e grade | Equivalência exaustiva pequena, SWAP, ponte, mapeamento e fatos de zero. |
| S4 | MCP integrado e CLI | Paridade, schemas experimentais versionados, limites. |
| S5 | ASE, escalonamento, objetivos e QFC/JCS | Contratos de síntese com restrições não verificáveis não são aceitos como verificados. |
| S6 | Teleportação e protocolos | Seis estados, referência, consumo, falha. |
| S7 | Otimização e OpenQASM | Benchmarks e compatibilidade verificada. |
| S8 | QEC e modalidades | Referência independente. |
| S9 | Laboratório relacional e extensões de ASE | Pesquisa independente; reprodução antes de inovação. |

A primeira implementação publicável deverá favorecer um núcleo pequeno, verificável e bem testado, sem perseguir inicialmente a abrangência de uma HDL como SystemVerilog. Não implementar todos os tipos e backends antes de assegurar a física ideal, a linearidade e a validação. Um modelo de linguagem de grande porte (LLM) não deverá ser requisito para compilar.

### 15.1 Estrutura editorial para evolução em livro

Volume I: fundamentos da mecânica quântica computacional; circuitos e estados; modelos de arquitetura; aprender QF-HDL; Bell, GHZ, teleportação; exercícios.

Volume II: projeto de linguagem; análise léxica e sintática; tipos lineares e efeitos; IR; passes de compilação; equivalência; compilação Rust; testes de conformidade.

Volume III: malhas reconfiguráveis; mapeamento; agendamento; QEC; redes; perfis; MCP; experimentação e métodos científicos.

Cada capítulo futuro deve conter um problema, derivação, exemplo mínimo, implementação em Rust, teste reproduzível, exercícios e leitura original. Usar versão da linguagem fixa para os exemplos. Não publicar como livro de software funcional até que os exemplos sejam executados contra o compilador.

## 16. Complemento histórico: Inovação Tecnológica como trilha de descoberta

Foram pesquisados artigos do portal brasileiro para identificar ideias históricas e recentes. As matérias são fontes secundárias úteis para descoberta, não substituem artigos primários.

| Matéria selecionada | Leitura científica e implicação |
|---|---|
| [Mais um passo rumo ao computador quântico (2003)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=010150031104&id=010150031104) | Marco histórico de portas quânticas em estado sólido. Motivação: começar com primitivas mínimas; não repetir a afirmação ampla de superioridade para qualquer computação. |
| [Brasileiro cria novo design radical de computador quântico (2017)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=brasileiro-cria-novo-design-radical-computador-quantico&id=010150170908) | Tosi et al. [R44] propõem arquitetura de silício com acoplamentos robustos de longo alcance. Inspiração: arestas com capacidades físicas variadas, não somente adjacência geométrica. |
| [Computação quântica sem erros é demonstrada na prática (2022)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=computacao-quantica-sem-erros-demonstrada-pratica&id=010150220526) | Ponto de entrada para QEC. O título não permite concluir ausência total de erros; avaliar código, operação, distância e erro residual. Não se usou essa manchete como evidência primária. |
| [Computador quântico pode chegar a 100.000 qubits atômicos (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=qubits-atomicos&id=010150260116) | A literatura primária [R45–R46] distingue 6.100 átomos altamente coerentes, demonstração com mais de 1.000 átomos e potencial de mais de 100.000 armadilhas. Isso não é demonstração de 100.000 qubits lógicos ou de computação universal nessa escala. Inspira malhas esparsas com ocupação dinâmica e planejamento por zonas. |
| [Computadores quânticos saltam para dimensões mais elevadas (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=computadores-quanticos-dimensoes-elevadas&id=010150260505) | Artigo primário [R47] trata porta controlada de fase para qudits fotônicos, incluindo protocolo com sinalização de sucesso (*heralded*). Inspiração: tipo paramétrico e canais probabilísticos, sem pressupor universalidade física. |
| [Tempo intrínseco sem relógio (2026)](https://www.inovacaotecnologica.com.br/noticias/noticia.php?artigo=tempo-intrinseco-sem-relogio&id=010130261208) | Motivação original do projeto; referência fundamental [R23] é de 2021. Inspira laboratório de dinâmica relacional, separado do escalonador convencional. |

## Conclusão

O caminho mais defensável é criar uma linguagem pequena na superfície, profunda na semântica, capaz de explicar o que o compilador decidiu. O diferencial científico a investigar não é criar mais portas, mas integrar recursos, contratos de síntese, reconfiguração e análise ciente de estado em um motor adaptativo verificável, inclusive comunicação quântica e tipos de próxima geração. MCP pode tornar essa engenharia acessível a agentes, desde que a IA não substitua a validação.

A contribuição científica dependerá da capacidade de medir, reproduzir e, quando a evidência assim indicar, refutar as hipóteses formuladas.

---

# Apêndice A — Verificação matemática local

Foi executado um script Python sem dependências externas para conferir três propriedades: normalização de Bell; igualdade do operador CX(0,2) com SWAP(0,1) → CX(1,2) → SWAP(0,1) sobre todos os oito estados de base; estado de história cíclico T=2 com U=X, invariante sob X_C⊗X_S e estados condicionais |0⟩ e |1⟩ com probabilidade 1/2.

**Resultado original observado:** PASS: Bell + norm; routing equivalence on 8 basis states; cyclic relational history (2 clock outcomes). Tolerância de 10^-12. Isso não valida a linguagem, Rust, hardware ou hipóteses de desempenho. Eis o script executado:

~~~python
import math, cmath
def apply(state,n,q,m):
    out=state[:]
    for i in range(1<<n):
        if i&(1<<q): continue
        j=i|(1<<q)
        out[i]=m[0][0]*state[i]+m[0][1]*state[j]
        out[j]=m[1][0]*state[i]+m[1][1]*state[j]
    return out
def cx(s,c,t):
    out=[0j]*len(s)
    for i,a in enumerate(s): out[i^((1<<t) if i&(1<<c) else 0)]=a
    return out
def swap(s,a,b):
    return cx(cx(cx(s,a,b),b,a),a,b)
def close(a,b): return max(abs(x-y) for x,y in zip(a,b))<1e-12
H=[[1/math.sqrt(2),1/math.sqrt(2)],[1/math.sqrt(2),-1/math.sqrt(2)]]
s=apply([1+0j]+[0j]*7,3,0,H)
direct=cx(s,0,2)
routed=swap(cx(swap(s,0,1),1,2),0,1)
assert close(direct,routed)
assert abs(sum(abs(x)**2 for x in direct)-1)<1e-12
# Verify routing on all 8 computational basis inputs, not just the Bell input.
for k in range(8):
    s=[complex(i==k) for i in range(8)]
    assert close(cx(s,0,2),swap(cx(swap(s,0,1),1,2),0,1))
# Cyclic history state of clock dimension 2 with system operation X.
# |Psi>=(|00>+|11>)/sqrt(2); (X_C tensor X_S)|Psi>=|Psi>.
s=[1/math.sqrt(2),0,0,1/math.sqrt(2)]
assert close(s,s[::-1])
for t in range(2):
    cond=[s[t],s[t+2]]
    p=sum(abs(x)**2 for x in cond)
    assert abs(p-.5)<1e-12
    assert close([a/math.sqrt(p) for a in cond],[complex(i==t) for i in range(2)])
print("PASS: Bell + norm; routing equivalence on 8 basis states; cyclic relational history (2 clock outcomes).")
~~~

## A.1 Verificações adicionais da revisão 1

Foram testadas duas novas propriedades com um segundo script independente de bibliotecas externas: a equivalência do roteamento em uma linha de quatro sítios para os 16 estados da base computacional, com e sem restauração do mapeamento; e a teleportação ideal de seis estados puros de referência (±X, ±Y e ±Z), além de uma entrada emaranhada com qubit externo, considerando os quatro resultados de medição em cada caso. As 28 ramificações de teleportação foram verificadas individualmente, inclusive quanto à probabilidade 1/4. A tolerância numérica foi 10^-12.

**Resultados observados:** PASS nos dois testes. Esses resultados verificam os circuitos matemáticos de referência, não um compilador ou hardware real.

~~~python
# Verificação adicional: roteamento de 4 sítios e teleporte.
# Convenção do vetor: bit k corresponde ao qubit k (little-endian).
import math
def gate(s,q,m):
    out=s[:]
    for i in range(len(s)):
        if i & (1<<q): continue
        j=i|(1<<q)
        out[i]=m[0][0]*s[i]+m[0][1]*s[j]
        out[j]=m[1][0]*s[i]+m[1][1]*s[j]
    return out
def cx(s,c,t):
    out=[0j]*len(s)
    for i,a in enumerate(s):
        out[i^((1<<t) if i&(1<<c) else 0)]=a
    return out
def swap(s,a,b):
    return cx(cx(cx(s,a,b),b,a),a,b)
def close(a,b): return max(abs(x-y) for x,y in zip(a,b))<1e-12
H=[[1/math.sqrt(2),1/math.sqrt(2)],[1/math.sqrt(2),-1/math.sqrt(2)]]
X=[[0,1],[1,0]]
Z=[[1,0],[0,-1]]
for k in range(16):
    s=[complex(i==k) for i in range(16)]
    forward=cx(swap(swap(s,0,1),1,2),2,3)
    expected=cx(s,0,3)
    assert close(forward,swap(swap(expected,0,1),1,2))
    assert close(swap(swap(forward,1,2),0,1),expected)
print("PASS: line4 routing, 16 basis inputs, with and without restored layout")
def teleport_branches(src,reference=False):
    n=4 if reference else 3
    # src=q0, sender resource=q1, receiver=q2, optional reference=q3.
    s=[0j]*(1<<n)
    for i,a in enumerate(src):
        s[(i&1)|((i>>1)<<3)]=a
    s=cx(gate(s,1,H),1,2)
    s=gate(cx(s,0,1),0,H)
    for mz in range(2):
        for mx in range(2):
            branch=[a if (i&1)==mz and ((i>>1)&1)==mx else 0j for i,a in enumerate(s)]
            prob=sum(abs(a)**2 for a in branch)
            assert abs(prob-.25)<1e-12
            branch=[a/math.sqrt(prob) for a in branch]
            if mx: branch=gate(branch,2,X)
            if mz: branch=gate(branch,2,Z)
            out=[branch[mz|(mx<<1)|((i&1)<<2)|((i>>1)<<3)] for i in range(len(src))]
            assert close(src,out) # global phase also matches this convention
v=1/math.sqrt(2)
for src in ([1,0],[0,1],[v,v],[v,-v],[v,1j*v],[v,-1j*v]):
    teleport_branches(src)
teleport_branches([v,0,0,v],True)
print("PASS: teleportation, 6 pure inputs + entangled reference, all 4 branches each")
~~~

## A.2 Revisão 3 — busca exaustiva e síntese ciente de estado

A BFS abaixo explora mapas lineares binários invertíveis (GF(2)), a partir da identidade, por CX bidirecionais entre vizinhos. Cada aresta custa uma porta, de modo que a primeira chegada a uma transformação-alvo é ótima nesse espaço finito. Para mapa final livre, o conjunto-alvo contém permutações das linhas do mapa de CX remoto; o compilador deve registrar o mapa correspondente. As construções são testadas nos estados de base, o que implica igualdade linear em superposições e com referências externas dentro do modelo ideal. A construção de Bell é validada no subespaço de preparação, não como unitária genérica. O script também verifica a transferência de estado para destino limpo por duas CX.

**Resultado observado:** linha de três sítios: 4 CX com ou sem restauração; linha de quatro sítios: 8 CX com restauração, 7 sem; Bell: 3 CX na linha de três e 5 CX em três camadas na de quatro; transferência de destino limpo: PASS. O teste aceita somente o modelo ideal de CX e as pré-condições especificadas; não valida custos físicos.

~~~python
from collections import deque
from itertools import permutations
from math import sqrt
def shortest(n, free):
    start = tuple(1 << i for i in range(n))
    target = list(start)
    target[-1] ^= target[0]
    target = tuple(target)
    targets = {target}
    if free:
        targets = {tuple(target[i] for i in p)
                   for p in permutations(range(n))}
    gates = [(i, j) for i in range(n) for j in (i-1, i+1)
             if 0 <= j < n]
    paths = {start: ()}
    queue = deque([start])
    while queue:
        state = queue.popleft()
        if state in targets:
            return paths[state], state
        for c, t in gates:
            v = list(state)
            v[t] ^= v[c]
            v = tuple(v)
            if v not in paths:
                paths[v] = paths[state] + ((c,t),)
                queue.append(v)
    raise AssertionError("unreachable")
def cx_bits(x, c, t):
    return x ^ (((x >> c) & 1) << t)
def circuit(x, gates):
    for c,t in gates:
        x = cx_bits(x,c,t)
    return x
for n, want_fixed, want_free in [(3,4,4),(4,8,7)]:
    fixed, _ = shortest(n, False)
    free, rows = shortest(n, True)
    assert (len(fixed), len(free)) == (want_fixed,want_free)
    for x in range(1 << n):
        assert circuit(x, fixed) == cx_bits(x,0,n-1)
        expected = sum(((x & v).bit_count() % 2) << j
                       for j,v in enumerate(rows))
        assert circuit(x, free) == expected
    print(f"line{n}: fixed={len(fixed)}, free={len(free)}, path={fixed}")
# States prepared from all zero after one H at the specified site.
# CX permutations map the two nonzero basis amplitudes exactly.
for n, h, layers, end in [
    (3,0,[[(0,1)],[(1,2)],[(0,1)]],0b101),
    (4,1,[[(1,2)],[(1,0),(2,3)],[(0,1),(3,2)]],0b1001)
]:
    for layer in layers:
        sites = [v for gate in layer for v in gate]
        assert len(sites) == len(set(sites))
        assert all(abs(c-t)==1 for c,t in layer)
    gates = [g for layer in layers for g in layer]
    assert circuit(0,gates)==0
    assert circuit(1<<h,gates)==end
    assert abs(2*(1/sqrt(2))**2-1)<1e-12
    print(f"Bell line{n}: {len(gates)} CX, {len(layers)} layers")
# Transfer an unknown source to a clean target. For arbitrary
# external reference, equality extends by linearity on this subspace.
for b in (0,1):
    for ref in (0,1):
        inp = b | (ref<<2)
        out = circuit(inp, [(0,1),(1,0)])
        assert out == (b<<1) | (ref<<2)
print("PASS: 2-CX clean-target transfer incl. external reference")
~~~

## A.3 Revisão 4 — verificações automatizadas da implementação de referência

As verificações abaixo são executadas pela suíte de testes da implementação (`cargo test --workspace`, testes do Studio e o teste diferencial do Apêndice C.1). Elas atestam o comportamento do código nos casos cobertos; não são prova formal, benchmark nem medida em hardware.

| Verificação | O que é conferido |
|---|---|
| Matrizes das portas padrão | As 36 portas de `stdgates.inc` do OpenQASM 3 contra matrizes de referência, exatas ou a menos de fase global, conforme declarado. |
| JCS | Vetores de teste da RFC 8785, inclusive números e ordenação UTF-16 de chaves. |
| QFC | Selagem determinística (bytes idênticos entre execuções), rejeição de chaves duplicadas, detecção de adulteração e reprodução a partir da fonte. |
| Bell na `AdaptiveLine` (§7.2) | Plano com o acoplador 0↔3 ligado, uma porta de dois qubits (ótima no escopo porta a porta), latência de 1,25 µs ≤ 2 µs e 15/15 verificações do verificador independente. |
| Teleportação e realimentação | Distribuições exatas por enumeração de ramos; marginais conferidas contra valores analíticos (por exemplo, sin²(0,35)). |
| Estatística | Frequências amostradas comparadas às probabilidades exatas por intervalo de Wilson e teste χ² de aderência, nunca por igualdade. |
| OpenQASM 3 | Importação e exportação com relatório de perdas; ida e volta preserva a distribuição exata dos exemplos. |
| Modo Aprender do Studio | Para os sete exercícios, a solução de referência passa e o enunciado inicial não passa. |
| Contrato Studio–motor | Saída do motor gravada e validada contra os esquemas de tempo de execução da interface. |
| Chamadas com resultado (revisão 6) | `Teleport` chamado de outro módulo: dois saltos reproduzem sin²(0,35) exatamente, e o plano do chamador passa no verificador independente. Reutilizar o argumento consumido (E1001), deixar o resultado sem liberação ou descartá-lo (E1005) e aridade genérica errada (E1015) são rejeitados. |
| Independência do verificador (revisão 7) | Planos com `qubits`, `depth` ou `risk` adulterados são refutados pela checagem correspondente, e os requisitos são avaliados sobre métricas recalculadas. `risk` sem a taxa de uma operação usada é desconhecida e o veredito é `inconclusive`; `require swaps` fica indecidido no verificador; um plano refutado não é exportado; laços e chamadas que excedem o limite de elaboração param com E1020. |
| Exemplos do §5 e do §8.2 (revisão 6) | Os blocos de cada seção, reunidos em ordem num único arquivo, passam no `qf check` completo sem erros nem avisos, no manuscrito em português e no em inglês. |

# Apêndice B — Glossário técnico e convenções editoriais

A terminologia brasileira será preferida quando consolidada e inequívoca. Termos ingleses estabelecidos no mercado serão preservados quando facilitarem a comunicação com documentação, ferramentas e literatura internacional. Identificadores, palavras reservadas e nomes de ferramentas não são traduzidos.

| Termo adotado | Equivalente ou explicação |
|---|---|
| Acoplador (*coupler*) | Recurso que viabiliza interação entre qubits. |
| Ancilla | Qubit auxiliar, empregado em cálculos intermediários ou extração de síndrome. |
| Backend | Camada de execução ou geração de código específica de um alvo. |
| Adaptive Synthesis Engine (ASE) | Motor proposto que compara e valida estratégias legais de síntese. |
| Bridge gate | Construção de interação não adjacente usando portas locais com preservação do mapa. |
| Baseline | Referência comparativa predefinida. |
| Benchmark | Teste comparativo com metodologia e métricas explícitas. |
| Bitstream | Formato de configuração; QFC é sua analogia virtual, não um arquivo de FPGA física. |
| Checkpoint | Ponto de restauração de estado clássico do simulador. |
| Contrato de Síntese (*Synthesis Contract*) | Conceito da QF-HDL que reúne restrições obrigatórias, objetivos de otimização e, quando aplicável, diretrizes de posicionamento no alvo. |
| Crosstalk | Interferência cruzada entre recursos ou linhas de controle. |
| Deploy / implantação | Seleção e configuração do alvo conforme requisitos do programa. |
| Gate / porta quântica | Operação elementar, geralmente unitária quando se trata de gate de circuito ideal. |
| Hard constraint | Restrição obrigatória; deve ser satisfeita para aceitação. |
| Heralding | Sinalização clássica de ocorrência bem-sucedida de um evento quântico probabilístico. |
| Lowering | Tradução de uma representação em outra de menor nível de abstração. |
| JCS | JSON Canonicalization Scheme, RFC 8785. |
| Implementação de referência | Implementação experimental que acompanha a especificação e cujo comportamento é verificado por testes; não é release estável nem define a linguagem sozinha. |
| Mapping / mapeamento | Associação entre identidades de qubits e sítios do alvo. |
| Ownership / propriedade | Controle exclusivo e rastreável de uma referência a um recurso. |
| Parser / lexer | Analisador sintático / analisador léxico. |
| QEC | Correção de erros quânticos (*quantum error correction*). |
| QFT | Transformada quântica de Fourier. |
| Routing / roteamento | Inserção ou seleção de operações que realizam interações sob restrições de conectividade. |
| Scheduling / escalonamento | Ordenação temporal de operações e alocação de recursos. |
| Seed | Semente do gerador pseudoaleatório para experimentos reproduzíveis. |
| Shots | Repetições de um circuito ou experimento para coleta estatística. |
| Soft constraint | Restrição desejável, cuja violação pode ser admitida segundo o modelo de otimização; na QF-HDL, preferências são objetivos ordenados, não restrições obrigatórias. |
| State-Aware Quantum Synthesis | Síntese condicionada a fatos demonstrados sobre o estado; não leitura de amplitudes arbitrárias. |
| Statevector | Vetor de estado puro em uma base especificada. |
| Teste diferencial (*differential testing*) | Comparação de duas implementações independentes sobre as mesmas entradas; toda divergência é falha ou exceção documentada. |
| Uncomputation | Reversão de cálculos auxiliares para remover informação intermediária sem alterar o resultado pretendido. |

# Apêndice C — Reconhecedor sintático e testes de conformidade

O script abaixo lê a EBNF da seção 11 diretamente e constrói um reconhecedor por combinadores de parser (Python com pyparsing 3.3.2). Salvar o bloco como `check_grammar.py`, instalar a dependência em ambiente isolado e executar `python check_grammar.py QF-HDL-v0.1-Manuscrito-de-Pesquisa.md`. Os blocos nucleares são analisados separadamente com prefixo de versão quando necessário. Extensões identificadas por // experimental: são deliberadamente excluídas. Inclui casos positivos adicionais e negativos. Não verifica símbolos, tipos, semântica, aridade, ownership ou viabilidade; a gramática de superfície não é um compilador.

**Resultado observado:** PASS — 11 fragmentos nucleares, 4 casos positivos adicionais, 9 casos negativos rejeitados; 3 extensões experimentais excluídas (revisão 4: um caso negativo acrescentado para a produção `error`; revisão 6: um caso positivo e dois negativos para chamadas com resultado e argumentos genéricos). As entradas positivas adicionais são casos sintáticos, não programas semanticamente verificados.

~~~python
# Reference syntax recognizer; requires pyparsing (tested 3.3.2).
# Reads EBNF and source examples directly from the manuscript.
import re, sys
from pathlib import Path
import pyparsing as pp
def grammar_from_ebnf(source):
    # Grammar notation: quoted literals, /regex/, comma sequence,
    # | choice, [] optional, {} repetition and () grouping.
    tokens = re.findall(r'"[^"]*"|/[^/]+/|[A-Za-z_][A-Za-z_0-9]*|[=;,|()\[\]{}]', source)
    rules = {}
    i = 0
    while i < len(tokens):
        name, eq = tokens[i:i+2]
        assert eq == "=" and name not in rules
        i += 2
        j = i
        while tokens[i] != ";":
            i += 1
        rules[name] = tokens[j:i]
        i += 1
    forms = {name: pp.Forward() for name in rules}
    keywords = {t[1:-1] for t in tokens if t.startswith('"')
                and re.fullmatch(r'[A-Za-z_][A-Za-z_0-9]*', t[1:-1])}
    # Identifiers cannot be reserved words; name permits capability keywords.
    reserved = "(?!(?:" + "|".join(sorted(keywords)) + r")\b)"
    closing = {"(": ")", "[": "]", "{": "}"}
    def build(parts, rule):
        pos = 0
        def take():
            nonlocal pos
            t = parts[pos]
            pos += 1
            return t
        def atom():
            t = take()
            if t in closing:
                value = choice()
                assert take() == closing[t]
                return {"(": lambda x:x, "[": pp.Optional,
                        "{": pp.ZeroOrMore}[t](value)
            if t.startswith('"'):
                v = t[1:-1]
                return pp.Keyword(v) if v in keywords else pp.Literal(v)
            if t.startswith("/"):
                return pp.Regex((reserved if rule == "id" else "") + t[1:-1])
            return forms[t]
        def seq():
            values = [atom()]
            while pos < len(parts) and parts[pos] == ",":
                take()
                values.append(atom())
            return pp.And(values)
        def choice():
            values = [seq()]
            while pos < len(parts) and parts[pos] == "|":
                take()
                values.append(seq())
            return pp.MatchFirst(values)
        out = choice()
        assert pos == len(parts), (rule, parts[pos:])
        return out
    for name, parts in rules.items():
        forms[name] <<= build(parts, name)
    return forms["file"].ignore(pp.cpp_style_comment)
def run(path):
    text = Path(path).read_text(encoding="utf-8")
    grammar = re.search(r"^~~~ebnf\n(.*?)^~~~$", text, re.M|re.S)[1]
    parser = grammar_from_ebnf(grammar)
    ok = experimental = 0
    for code in re.findall(r"^~~~qfhdl\n(.*?)^~~~$", text, re.M|re.S):
        if code.lstrip().startswith("// experimental:"):
            experimental += 1
            continue
        if not code.lstrip().startswith("qfhdl"):
            code = "qfhdl 0.1;\n" + code
        parser.parse_string(code, parse_all=True)
        ok += 1
    good = [
        "qfhdl 0.1; module M<const N:uint,const K:uint>() {qubit q[N] @port(data); rz(-pi/4) q[0]; if true && !false || 1!=2 {x q[0];}}",
        "qfhdl 0.1; deploy GHZ<5> on F {place data[2] at 5; require latency <= 2us;}",
        "qfhdl 0.1; module M() {qubit q[3]; for i in 1..3 {h q[i];}}",
        "qfhdl 0.1; module M() {qubit q; let r = Teleport(q); let m = GHZ<3>(); Spread<N, 2>(r); let c = n < 3;}",
    ]
    bad = [
        "qfhdl 0.1; module M(){qubit q; return measure q;}",
        "qfhdl 0.1; module M(){qubit q; h q}",
        "qfhdl 0.1; deploy M on F {place data[] at 1;}",
        "qfhdl 0.1; module M(){qubit measure;}",
        "qfhdl 0.1; module M(){if 1 && {}}",
        "qfhdl 0.1; module M(){qubit q; h q; } junk",
        "qfhdl 0.1; fabric F { error cx = 1us; }",
        "qfhdl 0.1; module M(){let r = adjoint U(q);}",
        "qfhdl 0.1; module M(){G<>(q);}",
    ]
    for code in good:
        parser.parse_string(code, parse_all=True)
    for code in bad:
        try:
            parser.parse_string(code, parse_all=True)
        except pp.ParseBaseException:
            continue
        raise AssertionError("accepted invalid syntax: " + code)
    print(f"PASS: {ok} core fragments; {len(good)} additional valid; "
          f"{len(bad)} invalid rejected; {experimental} experimental excluded")
if __name__ == "__main__":
    run(sys.argv[1])
~~~

## C.1 Revisão 4 — teste diferencial com o parser Rust

O diretório `conformance/` da implementação executa o reconhecedor acima, extraído deste manuscrito, e o parser Rust (`qf check --syntax-only`) sobre os mesmos casos: os blocos `qfhdl` do manuscrito, os casos deste apêndice, um corpus de casos válidos e inválidos e mutações determinísticas desses casos (sementes fixas). Toda divergência faz o teste falhar, salvo se coberta por uma exceção registrada, com padrão de verificação e justificativa; uma exceção que deixa de ser necessária é sinalizada como obsoleta. Até a revisão 3, a única exceção era a produção `error` de `fabric`, aceita pela implementação e ausente da EBNF; com a revisão 4 ela entra na gramática e a exceção é removida.

# Referências bibliográficas e trilha de leitura

R01. CHEN, J.; WANG, L.; CHARBON, E.; WANG, B. Programmable architecture for quantum computing. Physical Review A, 88, 022311, 2013. https://doi.org/10.1103/PhysRevA.88.022311

R02. NETZER, G.; MARKIDIS, S. QHDL: a Low-Level Circuit Description Language for Quantum Computing. Computing Frontiers, 2023. https://doi.org/10.1145/3587135.3592191 — versão de autor: https://arxiv.org/abs/2305.09419

R03. NETZER, G.; HEGDE, P. R.; PENG, I.; MARKIDIS, S. Tightly-integrated quantum–classical computing using the QHDL hardware description language. Future Generation Computer Systems, 174, 107977, 2026. https://doi.org/10.1016/j.future.2025.107977

R04. CROSS, A. et al. OpenQASM 3: A Broader and Deeper Quantum Assembly Language. ACM Transactions on Quantum Computing, 2022. https://doi.org/10.1145/3505636 — https://openqasm.com/language/ ; https://github.com/openqasm/openqasm

R05. GREEN, A. S. et al. Quipper: a scalable quantum programming language. PLDI, 2013. https://doi.org/10.1145/2491956.2462177

R06. MICROSOFT. Q# documentation, functor application. https://learn.microsoft.com/en-us/azure/quantum/user-guide/language/expressions/functorapplication

R07. BICHSEL, B.; BAADER, M.; GEHR, T.; VECHEV, M. Silq: A High-Level Quantum Language with Safe Uncomputation and Intuitive Semantics. PLDI, 2020. https://doi.org/10.1145/3385412.3386007

R08. PAYKIN, J.; RAND, R.; ZDANCEWIC, S. QWIRE: a core language for quantum circuits. POPL, 2017. https://doi.org/10.1145/3009837.3009894

R09. QSSA: An SSA-based IR for Quantum Computing. CC, 2022. https://doi.org/10.1145/3497776.3517772 ; https://arxiv.org/abs/2109.02409

R10. HIETALA, K. et al. A Verified Optimizer for Quantum Circuits. POPL, 2021. https://rand.cs.uchicago.edu/publication/hietala-2021-verified/

R11. QIR ALLIANCE. Scope and specification. https://github.com/qir-alliance/qir-spec

R12. NIGAM, R.; THOMAS, S.; LI, Z.; SAMPSON, A. A compiler infrastructure for accelerator generators. ASPLOS, 2021. https://doi.org/10.1145/3445814.3446712

R13. CHONG, F. T.; FRANKLIN, D.; MARTONOSI, M. Programming languages and compiler design for realistic quantum hardware. Nature, 549, 180–187, 2017. https://doi.org/10.1038/nature23459 — EPiQC formal constrained compilation: https://www.epiqc.cs.uchicago.edu/formal-constraint-based-compilation

R14. LI, G.; DING, Y.; XIE, Y. Tackling the Qubit Mapping Problem for NISQ-Era Quantum Devices. ASPLOS, 2019. https://doi.org/10.1145/3297858.3304023

R15. BLUVSTEIN, D. et al. Logical quantum processor based on reconfigurable atom arrays. Nature, 626, 58–65, 2024. https://doi.org/10.1038/s41586-023-06927-3

R16. WANG, H. et al. Atomique: A Quantum Compiler for Reconfigurable Neutral Atom Arrays. ISCA, 2024. https://hanlab.mit.edu/projects/atomique

R17. MQT QMAP. Zoned Neutral Atom Compiler. https://github.com/munich-quantum-toolkit/qmap/blob/main/docs/na_zoned_compiler.md

R18. NetQASM — A low-level instruction set architecture for hybrid quantum-classical programs in a quantum internet, 2022. https://doi.org/10.1088/2058-9565/ac753f

R19. VAN DER VECHT, B.; YÜCEL, A. T.; JIROVSKÁ, H.; WEHNER, S. Qoala: an Application Execution Environment for Quantum Internet Nodes, 2025. https://arxiv.org/abs/2502.17296

R20. DELLE DONNE, C. et al. An operating system for executing applications on quantum network nodes. Nature, 2025. https://doi.org/10.1038/s41586-025-08704-w — complementar: A Modular Quantum Network Architecture for Integrating Network Scheduling with Local Program Execution. https://arxiv.org/abs/2503.12582

R21. MAIN, D. et al. Distributed quantum computing across an optical network link. Nature, 2025. https://doi.org/10.1038/s41586-024-08404-x

R22. PAGE, D. N.; WOOTTERS, W. K. Evolution without evolution: Dynamics described by stationary observables. Physical Review D, 27, 2885, 1983. https://doi.org/10.1103/PhysRevD.27.2885

R23. HÖHN, P. A.; SMITH, A. R. H.; LOCK, M. P. E. Trinity of relational quantum dynamics. Physical Review D, 104, 066001, 2021. https://doi.org/10.1103/PhysRevD.104.066001

R24. GOOGLE QUANTUM AI AND COLLABORATORS. Quantum error correction below the surface code threshold. Nature, 638, 920–926, 2025. https://doi.org/10.1038/s41586-024-08449-y

R25. Reinforcement learning control of quantum error correction. Nature, 2026. https://doi.org/10.1038/s41586-026-10759-2

R26. A fault-tolerant neutral-atom architecture for universal quantum computation. Nature, 649, 39–46, 2026. https://doi.org/10.1038/s41586-025-09848-5

R27. A 98-qubit trapped-ion quantum computer with all-to-all connectivity. Nature, 2026. https://doi.org/10.1038/s41586-026-10676-4

R28. Error correction of a logical qubit encoded in a single atomic ion. Nature Physics, 22, 1446–1452, 2026. https://doi.org/10.1038/s41567-026-03315-2

R29. A digitally controlled silicon quantum processing unit. Nature, 2026. https://doi.org/10.1038/s41586-026-10754-7

R30. Simultaneous high-fidelity single-qubit gates in a spin qubit array. Nature Physics, 2026. https://doi.org/10.1038/s41567-026-03466-2

R31. A manufacturable platform for photonic quantum computing. Nature, 641, 876–883, 2025. https://doi.org/10.1038/s41586-025-08820-7

R32. Scaling and networking a modular photonic quantum computer. Nature, 638, 912–919, 2025. https://doi.org/10.1038/s41586-024-08406-9

R33. ROY, S.; WETHERBEE, O. C.; FATEMI, V. Error semitransparent universal control of a bosonic logical qubit. Nature Communications, 17, 11441, 2026. https://doi.org/10.1038/s41467-026-78317-y

R34. Quantum error correction of qudits beyond break-even. Nature, 2025. https://doi.org/10.1038/s41586-025-08899-y

R35. Demonstration of low-overhead quantum error correction codes. Nature Physics, 22, 308–314, 2026. https://doi.org/10.1038/s41567-025-03157-4

R36. MICROSOFT AZURE QUANTUM. Interferometric single-shot parity measurement in InAs–Al hybrid devices. Nature, 638, 651–655, 2025. https://doi.org/10.1038/s41586-024-08445-2

R37. Quantum error correction well below the color code threshold. Preprint de outubro de 2026. https://arxiv.org/abs/2610.24077

R38. GOVINDANKUTTY, A. A study of qubit modalities in contemporary quantum computing. Review, 2026. https://doi.org/10.1007/s44464-026-00033-9

R39. BENNETT, C. H. et al. Teleporting an unknown quantum state via dual classical and Einstein-Podolsky-Rosen channels. Physical Review Letters, 70, 1895, 1993. https://doi.org/10.1103/PhysRevLett.70.1895

R40. MODEL CONTEXT PROTOCOL. SDK oficial Rust e documentação. https://github.com/modelcontextprotocol/rust-sdk ; https://modelcontextprotocol.io/

R41. MUNICH QUANTUM TOOLKIT. MQT Bench. https://github.com/munich-quantum-toolkit/bench

R42. MUNICH QUANTUM TOOLKIT. QCEC. https://github.com/munich-quantum-toolkit/qcec — método ZX: https://doi.org/10.1109/JETCAS.2022.3202204

R43. QUANTUMLIB. Stim. https://github.com/quantumlib/Stim/wiki

R44. TOSI, G. et al. Silicon quantum processor with robust long-distance qubit couplings. Nature Communications, 8, 450, 2017. https://doi.org/10.1038/s41467-017-00378-x

R45. MANETSCH, H. J. et al. A tweezer array with 6,100 highly coherent atomic qubits. Nature, 647, 60–67, 2025. https://doi.org/10.1038/s41586-025-09641-4

R46. HOLMAN, A. et al. Trapping of single atoms in metasurface optical tweezer arrays. Nature, 649, 859–865, 2026. https://doi.org/10.1038/s41586-025-09961-5

R47. Heralded high-dimensional photon–photon quantum gate. Nature Photonics, 20, 460–467, 2026. https://doi.org/10.1038/s41566-026-01846-x

R48. TAN, D. B.; BLUVSTEIN, D.; LUKIN, M. D.; CONG, J. Compiling Quantum Circuits for Dynamically Field-Programmable Neutral Atoms Array Processors. Quantum, 8, 1281, 2024. https://doi.org/10.22331/q-2024-03-14-1281

R49. TAN, D. B.; LIN, W.-H.; CONG, J. Compilation for Dynamically Field-Programmable Qubit Arrays with Efficient and Provably Near-Optimal Scheduling. 2024. https://arxiv.org/abs/2405.15095

R50. TAN, B.; CONG, J. Optimal layout synthesis for quantum computing. ICCAD, 2020. https://doi.org/10.1145/3400302.3415620

R51. QUANTINUUM. Guppy. https://docs.quantinuum.com/guppy/ — acesso em 09/12/2026.

R52. QUANTINUUM. HUGR Documentation. https://quantinuum.github.io/hugr/ — acesso em 09/12/2026.

R53. IBM. Qiskit transpiler documentation: Target. https://quantum.cloud.ibm.com/docs/en/api/qiskit/transpiler — acesso em 09/12/2026.

R54. SIVARAJAH, S.; DILKES, S.; COWTAN, A.; SIMMONS, W.; EDGINGTON, A.; DUNCAN, R. t|ket⟩: a retargetable compiler for NISQ devices. Quantum Science and Technology, 6, 014003, 2021 (online 2020). https://doi.org/10.1088/2058-9565/ab8e92

R55. QUERA COMPUTING. Bloqade e Bloqade Lanes. https://www.bloqade.quera.com/docs/ ; https://github.com/QuEraComputing/bloqade-lanes — acesso em 09/12/2026; Lanes em desenvolvimento.

R56. Exploiting the Extended Neighborhood of Hexagonal Qubit Architecture for Mapping Quantum Circuits. 2024. https://doi.org/10.1145/3688391 — referência para construção remote-CNOT.

R57. RUNDGREN, A.; JORDAN, B.; ERDTMAN, S. JSON Canonicalization Scheme (JCS). RFC 8785, 2020. https://www.rfc-editor.org/rfc/rfc8785.html

R58. MODEL CONTEXT PROTOCOL. Anúncio da revisão 2026-07-28. https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/blog/content/posts/2026-07-28-spec-ga/index.md — acesso em 09/12/2026.

R59. HEIM, B. et al. Quantum programming languages. Nature Reviews Physics, 2, 709–722, 2020. https://doi.org/10.1038/s42254-020-00245-7

R60. TEZAK, N.; NIEDERBERGER, A.; PAVLICHIN, D. S.; SARMA, G.; MABUCHI, H. Specification of photonic circuits using quantum hardware description language. Philosophical Transactions of the Royal Society A, 370, 2012. https://doi.org/10.1098/rsta.2011.0526 — preprint arXiv:1111.3081.

R61. YUAN, C.; McNALLY, C.; CARBIN, M. Twist: Sound Reasoning for Purity and Entanglement in Quantum Programs. Proceedings of the ACM on Programming Languages, 6 (POPL), artigo 30, 2022. https://doi.org/10.1145/3498691

R62. VOICHICK, F.; LI, L.; RAND, R.; HICKS, M. Qunity: A Unified Language for Quantum and Classical Computing. Proceedings of the ACM on Programming Languages, 7 (POPL), 921–951, 2023. https://doi.org/10.1145/3571225

---

**Fim da versão 0.1 — revisão editorial e técnica 7.** Antes de submissão acadêmica: completar metadados e leitura integral das fontes (incluindo autores ainda ausentes em parte das referências recentes e uniformização bibliográfica), formalizar as regras de tipos e a semântica operacional (§6.2), incluir ociosidade no modelo de risco (§7.2), definir a verificação de instâncias maiores (§7.4), estabilizar e lançar a implementação de referência, testar a interoperabilidade com ferramentas de terceiros e executar benchmarks pré-registrados. A implementação de referência e seus testes não substituem prova formal nem avaliação comparativa. O manuscrito e a implementação estão publicados no repositório público do projeto; nenhum artigo foi submetido a periódico ou conferência.
