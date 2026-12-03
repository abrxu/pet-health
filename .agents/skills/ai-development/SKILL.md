---
name: ai-development
description: "Implementa mudanças de software a partir de issues ou critérios de aceite. Use durante o desenvolvimento assistido por IA, incluindo mudanças preparadas para revisão no GitHub."
---

# Desenvolvimento assistido por IA

1. Leia a issue, o escopo autorizado e as instruções do repositório. Identifique a base e os cenários de aceite. Preserve mudanças de outros autores e trabalhe em uma branch dedicada quando publicar um PR.
2. Implemente a mudança pelos pontos de entrada normais do projeto. Verifique contratos existentes, dados anteriores e cenários de falha, reexecução e concorrência quando forem relevantes.
3. Rode os checks documentados para as áreas tocadas. Registre o comando, o SHA ou diff, o resultado e as lacunas. Use dados sintéticos quando precisar de exemplos de clientes ou registros.
4. Antes de publicar ou atualizar um PR, aplique [quality-gate](../quality-gate/SKILL.md). Use [pr-review](../pr-review/SKILL.md) para a autorrevisão e preserve as regras de publicação, aprovação e merge do repositório.
