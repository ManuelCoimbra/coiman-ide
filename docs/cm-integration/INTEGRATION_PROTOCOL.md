# Protocolo de integração Rust/CM

**Estado:** Proposta experimental  
**Formato inicial a avaliar:** JSON sobre stdin/stdout

Este documento descreve um contrato de referência para a prova de conceito. Não representa uma interface implementada ou estabilizada.

## 1. Regras

- stdout é reservado para mensagens do protocolo.
- Diagnósticos e logs são enviados para stderr.
- Cada mensagem é um documento JSON completo, terminado por newline.
- A codificação é UTF-8.
- O consumidor valida todos os campos.
- Mensagens inválidas produzem um erro estruturado.
- O protocolo tem uma versão explícita.

## 2. Pedido conceptual

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "operation": "find_all",
  "payload": {
    "text": "alpha beta alpha",
    "query": "alpha",
    "match_case": true,
    "whole_word": true,
    "regex": false,
    "limit": 100
  }
}
```

## 3. Resposta de sucesso conceptual

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "ok": true,
  "result": {
    "matches": [
      { "start": 0, "end": 5 },
      { "start": 11, "end": 16 }
    ]
  }
}
```

Os offsets do motor actual são offsets em caracteres, não offsets UTF-8 em bytes. O contrato deve manter essa definição ou documentar explicitamente qualquer conversão.

## 4. Resposta de erro conceptual

```json
{
  "protocol_version": 1,
  "request_id": "1",
  "ok": false,
  "error": {
    "code": "invalid_pattern",
    "message": "The regular expression is invalid"
  }
}
```

Os códigos apresentados são exemplos. A lista definitiva deve ser acordada antes da integração.

## 5. Operações candidatas para cm-find

- `find_all`: devolve intervalos de correspondências.
- `replacements`: devolve intervalos e texto de substituição.
- `replace_in_text`: devolve o texto final e o número de substituições.

O comportamento deve corresponder aos testes e à implementação de referência em Rust.

## 6. Limites e validação

A implementação deve definir:
- Tamanho máximo de cada mensagem.
- Número máximo de resultados.
- Comportamento para query vazia.
- Tratamento de padrões inválidos.
- Tratamento de correspondências vazias.
- Limites de tempo.
- Política para mensagens desconhecidas.
- Política para versões incompatíveis.

Não aceitar silenciosamente campos obrigatórios em falta ou tipos inesperados.

## 7. Ciclo de vida

A prova de conceito deve definir:
- Como iniciar o processo.
- Como confirmar que está pronto.
- Como enviar pedidos.
- Como associar respostas a pedidos.
- Como tratar timeout e saída inesperada.
- Como encerrar o processo.

## 8. Evolução

Alterações incompatíveis exigem uma nova versão do protocolo ou uma migração coordenada. Os testes de contrato devem ser executados nos dois lados.
