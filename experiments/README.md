# Experiências com CM no Coiman

Esta pasta contém provas de conceito da CM relacionadas com o Coiman IDE.

## Regras

- O código aqui presente é experimental.
- Não é compilado pelo workspace principal por defeito.
- Não é utilizado pelo lançamento estável.
- Cada experiência tem instruções próprias.
- Cada experiência identifica a versão CM necessária.
- Cada experiência inclui testes e limitações conhecidas.
- Não substituir código Rust sem aprovação registada em `docs/cm-integration/DECISIONS.md`.

## Experiência inicial proposta

`cm-find/` será a primeira experiência, caso seja aprovada a Etapa 1 do plano.

O objectivo é comparar uma implementação CM com `crates/coiman-core/src/editor/find.rs`.

## Estrutura recomendada

```text
experiments/
  README.md
  cm-find/
    README.md
    src/
    tests/
    benchmarks/
    results/
```

Os ficheiros da experiência só devem ser criados quando a versão CM, o mecanismo de execução e os comandos de compilação estiverem confirmados.

## Relação com a documentação

Consultar:
- `docs/cm-integration/STRATEGY.md`
- `docs/cm-integration/EXECUTION_PLAN.md`
- `docs/cm-integration/ARCHITECTURE.md`
- `docs/cm-integration/INTEGRATION_PROTOCOL.md`
- `docs/cm-integration/TESTING_STRATEGY.md`
