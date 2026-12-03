# Instruções para o Codex

## Código

Nunca escreva comentários no código, inclusive comentários de linha, de bloco e docstrings explicativas. Use nomes claros. A regra vale para qualquer linguagem e agente. Comentários de revisão no GitHub fazem parte do fluxo abaixo.

## Desenvolvimento assistido por IA

Ao implementar uma mudança a partir de issue, requisitos ou critérios de aceite, leia e siga [ai-development](.agents/skills/ai-development/SKILL.md). O [guia no GitHub](.github/CONTRIBUTING.md) explica o fluxo de desenvolvimento, o comando de quality gate e a revisão do PR.

## Quality gate e pull requests

- Ao preparar, abrir, atualizar ou marcar qualquer PR como pronto, leia e siga [quality-gate](.agents/skills/quality-gate/SKILL.md). Use o [template de PR](.github/pull_request_template.md) em todos os PRs, inclusive via CLI ou API. Registre o blast radius, as verificações e seus resultados para a revisão atual.
- Ao revisar o próprio diff ou um PR de terceiros, leia e siga [pr-review](.agents/skills/pr-review/SKILL.md). Trate a revisão semântica por IA como não determinística e sustente os achados com evidência. Em reviews no GitHub, publique feedback acionável nos trechos relevantes quando autorizado e use os prefixos `[BLOQUEANTE]` e `[NÃO BLOQUEANTE]`.
- Use os critérios de prontidão da skill para decidir quando manter o PR em draft e quando pedir revisão. Quando houver novos commits ou mudança relevante na base, reavalie o diff e atualize a evidência. Respeite as aprovações e regras de merge do GitHub.
- Um pedido de alteração local não autoriza publicar, abrir PR ou postar review. Aplique o fluxo localmente e publique apenas as ações solicitadas. Aprovação e merge exigem autorização própria.
