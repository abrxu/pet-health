# Fundamentos do quality gate

## Checks reproduzíveis e revisão não determinística

| Abordagem | O que demonstra | Uso no gate |
| --- | --- | --- |
| Verificação por regras ou testes | Um comando, versão, configuração e entrada fixados permitem repetir a observação. Exemplos incluem lint, tipos, análise estática baseada em regras e testes com oráculos definidos. A estabilidade depende do ambiente, dos dados e de fatores como relógio, rede e concorrência. | Exija checks com critérios objetivos e registre a revisão e o resultado. Sinalize flakiness e diferencie checks ausentes de resultados verdes. |
| Revisão semântica com IA | Sugere erros de lógica, incompatibilidades e cenários que merecem investigação. A saída pode variar com contexto, modelo e execução, e pode omitir problemas ou apontar falsos positivos. | Use como apoio. Confirme com contrato, fluxo demonstrável ou teste. Vários pareceres de IA sobre a mesma hipótese não equivalem a várias evidências independentes. |
| Julgamento humano | Decide sobre requisitos ambíguos, adequação do desenho, risco residual e aceitação de exceções. | Use a aprovação exigida pelas regras do repo. Registre exceções somente com autorização e evidência. |

A IA pode propor testes e invocar ferramentas de análise. A evidência vem do resultado verificável e da adequação do teste ao cenário, inclusive quando o código ou o teste foi escrito por IA. Quando possível, confirme que um teste de regressão falha com o comportamento anterior e passa com a correção. [GitHub sobre IA aplicada à segurança e qualidade](https://docs.github.com/en/code-security/responsible-use/security-and-quality-ai-features) · [GitHub sobre revisão assistida por Copilot](https://docs.github.com/en/copilot/responsible-use/agents)

## Práticas adotadas

- Revisar desenho, comportamento, complexidade e testes. Expressar a severidade e explicar o efeito de cada problema. [O que revisar, Google Engineering Practices](https://google.github.io/eng-practices/review/reviewer/looking-for.html) · [Como escrever comentários, Google Engineering Practices](https://google.github.io/eng-practices/review/reviewer/comments.html)
- Trabalhar em lotes pequenos e limitar exposição no rollout quando o risco justificar. Usar métricas e condições para interromper a propagação, com um caminho de recuperação compatível com os dados. [Lotes pequenos, DORA](https://dora.dev/capabilities/working-in-small-batches/) · [Canários, Google SRE Workbook](https://sre.google/workbook/canarying-releases/)
- Manter o template na branch padrão. O Codex também preenche o corpo de forma explícita ao abrir PR por CLI ou API. [Templates de PR, GitHub](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/creating-a-pull-request-template-for-your-repository)
- Aplicar exigências de merge por ruleset ou proteção de branch, conforme os checks e responsáveis reais do projeto. Definir checks obrigatórios, aprovações de responsáveis quando houver CODEOWNERS, revalidação de aprovações e resolução de conversas conforme a política adotada. Se a resolução de conversas for obrigatória, encerrar sugestões já decididas sem exigir sua implementação. As instruções e o template orientam o fluxo do Codex. As regras do GitHub fazem a imposição central. [Regras disponíveis no GitHub](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)
