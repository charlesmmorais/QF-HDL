# 13. Evidência QFC: `qf build`, `qf verify` e reprodução

[Índice](README.md) · Anterior: [Verificador independente](12-verificador.md) · Próximo: [OpenQASM](14-openqasm.md)

Um arquivo QFC registra uma compilação: o que foi compilado, com que ferramenta e opções, o plano escolhido, sua qualidade e o veredito do verificador. É selado por um hash, de modo que qualquer alteração é detectada, e pode ser reproduzido a partir da fonte. O nome lembra o *bitstream* de uma FPGA, mas o QFC é uma configuração virtual: não substitui calibração nem caracterização de hardware.

## Semântica

### Conteúdo

Um QFC é um objeto JSON com o esquema `qf.qfc.v1` e os membros:

| Membro | Conteúdo |
|---|---|
| `schema` | `qf.qfc.v1`. |
| `tool` | Nome e versão da ferramenta, versão da linguagem e da API. |
| `source` | Nome do arquivo-fonte, SHA-256 de seus bytes UTF-8 exatos e tamanho em bytes. O texto da fonte não é guardado. |
| `deploy` | Identificador `Módulo@Malha`, módulo, malha, argumentos genéricos e o texto do bloco `deploy`. |
| `fabric` | Nome, definição e hash da malha. |
| `ir` | Hash do circuito lógico elaborado. |
| `options` | Opções da síntese (posicionamentos, políticas, tamanho do conjunto de Pareto) e limites do verificador. |
| `units` | Unidades: tempo em picossegundos; definição de `risk`. |
| `plan` | O plano escolhido: circuito físico, mapas inicial e final, escalonamento, estratégias, premissas e métricas. |
| `quality` | O rótulo de qualidade ([capítulo 11](11-resultados-de-sintese.md)). |
| `lower_bounds`, `exploration`, `objectives` | Os limites inferiores, o que a busca cobriu e a ordem dos objetivos. |
| `verification` | O relatório do verificador ([capítulo 12](12-verificador.md)). |
| `hash` | O selo, descrito abaixo. |

Os tempos são picossegundos inteiros (`1150000` = 1,15 µs), e nenhum número do documento depende da máquina: a mesma fonte, com a mesma versão da ferramenta, produz os mesmos bytes.

### Selo

O membro `hash` registra o algoritmo (`sha-256`), a canonicalização (`rfc8785`), o domínio (`qf.qfc.v1`), o membro excluído (`hash`) e o valor:

```text
value = hex(SHA-256("qf.qfc.v1" ‖ 0x00 ‖ JCS(document ∖ {hash})))
```

Ou seja: o SHA-256 dos bytes ASCII `qf.qfc.v1`, de um byte 0x00 e da forma canônica JCS (RFC 8785) do documento sem o membro `hash`. O prefixo de domínio impede que o mesmo hash valide outro tipo de documento.

### Integridade e reprodução

**`qf verify ARQ.qfc`** confere a integridade: lê o documento, rejeita chaves duplicadas, números não finitos, inteiros fora de ±(2⁵³ − 1) e esquemas desconhecidos, recalcula o hash e o compara com o registrado. Integridade não é autenticidade: quem altera o arquivo pode recalcular o hash.

**`qf verify ARQ.qfc --source FONTE`** reproduz: compila a fonte de novo, com a implantação e as opções registradas, e exige um QFC idêntico byte a byte. Se não for, relata se a fonte e a versão da ferramenta coincidem com as registradas e quais membros diferem, comparados pela forma canônica.

| Comando | Esquema JSON | Código 0 quando |
|---|---|---|
| `qf build` | `qf.build.v1` | O veredito é `verified`. |
| `qf verify ARQ.qfc` | `qf.integrity.v1` | O arquivo está íntegro. |
| `qf verify ARQ.qfc --source FONTE` | `qf.reproduce.v1` | O QFC regenerado é idêntico. |

## Regras e limites

- `qf build` escreve o QFC ao lado da fonte, com a extensão `.qfc`, ou no caminho de `-o`; `--no-qfc` não escreve nada.
- Um QFC só é escrito quando há plano e o veredito não é `failed`. Um plano `inconclusive` é registrado com seu veredito.
- A reprodução exige a mesma versão da ferramenta: outra versão pode produzir outro plano, e o QFC registra a versão usada.

## Diagnósticos

Um QFC inválido ou alterado é relatado como `error: QFC: …`, com código de saída 1; não há código de catálogo.

## Exemplo

A implantação do [capítulo 10](10-implantacoes-e-contratos.md):

<!-- file: bell.qfhdl -->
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
$ qf build bell.qfhdl
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    verified (15 independent checks)
  wrote       bell.qfc  sha-256 [..]
$ qf verify bell.qfc
ok: bell.qfc is intact
  deploy      Bell@Line
  built by    qf-hdl [..]
  verifier    verified
  sha-256     [..]
$ qf verify bell.qfc --source bell.qfhdl
reproduced: byte-identical QFC regenerated from the source
  recorded    [..]
  regenerated [..]
```

Uma alteração do arquivo, mesmo de um só dígito, é detectada:

<!-- edit: bell.qfc | "makespan": 1150000 | "makespan": 1000000 -->

```console fails
$ qf verify bell.qfc
error: QFC: hash mismatch: recorded [..], computed [..]
```

Desfeita a alteração, uma mudança na fonte é detectada pela reprodução:

<!-- edit: bell.qfc | "makespan": 1000000 | "makespan": 1150000 -->
<!-- edit: bell.qfhdl | duration cx = 100ns; | duration cx = 90ns; -->

```console fails
$ qf verify bell.qfc --source bell.qfhdl
not reproduced: the regenerated QFC differs
  the source differs from the one recorded
  sections that differ: fabric, plan, source, verification
  recorded    [..]
  regenerated [..]
```

## Veja também

- Tutorial, [Lição 9 — Evidência e reprodutibilidade](../../tutorial/pt-BR/09-evidencia.md).
- [CLI](16-cli.md#qf-verify) para as opções de `qf verify`.

## Especificação

- Manuscrito, [§7.3 Reconfiguração transacional e bitstream](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#73-reconfiguração-transacional-e-bitstream): formato QFC normativo da revisão 4.
- Manuscrito, [§12.4 Evidência de compilação](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#124-evidência-de-compilação).
