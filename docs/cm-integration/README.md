# Integração da CM no Coiman IDE

Esta pasta reúne a estratégia, as decisões, os contratos e os critérios de validação da integração experimental da linguagem CM no Coiman IDE.

A integração é gradual. Rust continua a ser a base do Coiman enquanto cada experiência CM não demonstrar equivalência funcional, compatibilidade, desempenho aceitável e capacidade de manutenção.

## Documentos

| Documento | Conteúdo |
|---|---|
| [STRATEGY.md](STRATEGY.md) | Objectivos, princípios e âmbito |
| [EXECUTION_PLAN.md](EXECUTION_PLAN.md) | Etapas, entregáveis e critérios de conclusão |
| [DECISIONS.md](DECISIONS.md) | Registo de decisões e estado de aprovação |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Limites entre componentes Rust e CM |
| [INTEGRATION_PROTOCOL.md](INTEGRATION_PROTOCOL.md) | Proposta de comunicação e contratos |
| [TESTING_STRATEGY.md](TESTING_STRATEGY.md) | Testes, equivalência e integração contínua |

## Estado actual

- A integração CM está em fase de planeamento.
- A arquitectura actual do Coiman continua baseada num workspace Cargo.
- A lógica sem dependências da interface gráfica pertence a `crates/coiman-core`.
- O motor Rust de pesquisa e substituição está em `crates/coiman-core/src/editor/find.rs`.
- O piloto CM proposto é uma experiência isolada. Ainda não é uma dependência do Coiman.

## Regras de leitura

Os documentos distinguem propostas de decisões aprovadas. Uma proposta só passa a regra do projecto depois de ser aprovada e registada em [DECISIONS.md](DECISIONS.md).

Não interpretar exemplos de protocolo como uma implementação já existente. Não adicionar CM ao build normal do Coiman antes de existir uma decisão técnica e testes reproduzíveis.

## Primeiro passo

Recolher uma baseline do Coiman e preparar a experiência `experiments/cm-find/`. A implementação Rust existente deve permanecer intacta durante a comparação.
