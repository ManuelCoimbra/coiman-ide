# Registo de decisões da integração CM

**Estado geral:** Propostas por aprovar  
**Última revisão:** 2026-12-23

Este documento é a fonte de verdade para decisões sobre a integração. Uma proposta não é uma decisão aprovada.

## Estados

- **Proposta:** aguarda avaliação.
- **Aprovada:** aceite pelo responsável competente.
- **Rejeitada:** não será seguida.
- **Adiada:** será reavaliada mais tarde.
- **Substituída:** existe uma decisão posterior.

## DEC-001. Arquitectura híbrida Rust/CM

**Estado:** Proposta

Manter Rust e CM no mesmo produto, escolhendo a linguagem por componente. Não estabelecer uma meta de percentagem de código CM.

## DEC-002. Rust durante a fase experimental

**Estado:** Proposta

Manter Rust como base do Coiman enquanto a integração CM é avaliada. Não alterar o build estável antes da aprovação.

## DEC-003. Componentes isolados

**Estado:** Proposta

Introduzir CM através de experiências independentes. Primeiro candidato: motor de pesquisa e substituição em `crates/coiman-core/src/editor/find.rs`.

## DEC-004. Processo CM independente

**Estado:** Proposta

Avaliar primeiro um processo CM separado. Não assumir que esta é a arquitectura definitiva antes de medir o custo e verificar as capacidades da CM.

## DEC-005. JSON como protocolo inicial

**Estado:** Proposta

Avaliar JSON para pedidos e respostas. A versão do protocolo, os campos e os erros devem ser documentados antes de estabilizar a interface.

## DEC-006. Preservação de Rust

**Estado:** Proposta

Manter a implementação Rust durante a fase de comparação e até existir uma aprovação explícita de substituição.

## DEC-007. Contribuições sem CM

**Estado:** Proposta

Não exigir conhecimento de CM para tarefas Rust. Documentar as interfaces para permitir manutenção por colaboradores que não conheçam os detalhes da linguagem.

## DEC-008. Versões CM fixadas

**Estado:** Proposta

Fixar a versão do compilador e runtime usados por cada experiência. Lançamentos estáveis devem utilizar uma versão validada e reproduzível.

## DEC-009. Benchmarks

**Estado:** Proposta

Exigir medições comparáveis quando a migração possa afectar desempenho, arranque, memória, tamanho ou compilação.

## DEC-010. Rollback

**Estado:** Proposta

Cada componente integrado deve ter um procedimento de desactivação ou reversão testado.

## DEC-011. Expansão por componente

**Estado:** Proposta

Não iniciar novas migrações antes da avaliação do piloto anterior.

## DEC-012. Autoridade de aprovação

**Estado:** Proposta

O responsável pelo Coiman aprova alterações ao produto e migrações. O responsável pela CM é consultado quando a decisão afecta o compilador, runtime, biblioteca padrão ou linguagem. A validação técnica deve incluir os responsáveis pelos testes.

## Modelo para novas decisões

```markdown
## DEC-XXX. Título

- Estado: Proposta
- Data:
- Responsável:
- Revisores:

### Contexto
### Decisão
### Alternativas consideradas
### Justificação
### Consequências
### Referências
```

## Histórico de alterações

| Data | Alteração |
|---|---|
| 2026-12-23 | Criação das DEC-001 a DEC-012 como propostas |
