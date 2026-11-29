# Orientações do projeto bussola-do-vestibular

<!-- local-ai-tools:start -->
## Ambiente local obrigatório: AI Memory e Graphify

Leia e aplique também `C:/Users/lucas/OneDrive/Documentos/projetos/AGENTS.md`. AI Memory e Graphify estão instalados nativamente; AI Memory não usa Docker. Consulte ambos antes de tarefas técnicas, conforme os limites da ferramenta. Use a identidade de `.ai-memory.toml`, preserve o trabalho existente e atualize o grafo proporcional aos fontes alterados. Ao concluir, registre a continuidade e decisões pertinentes na memória. Não invente histórico, consultas ou validações.
<!-- local-ai-tools:end -->

## Estrutura e convenções

- `frontend/` contém a interface em React e TypeScript. Use `pnpm install` e `pnpm build` nessa pasta.
- `backend/` contém a API Rust/Axum em MVC. Organize cada domínio em `backend/src/modules/<domínio>/`, com as pastas `controllers/`, `models/`, `repositories/` e `services/`. Dê a arquivos, tipos e funções nomes que indiquem sua responsabilidade dentro do domínio. As views ficam no frontend.
- `database/` contém migrações e o catálogo inicial. O arquivo SQLite é local e fica fora do Git.
- Preserve os links oficiais, a edição, a fase e a página de cada questão. Use um único caderno quando as versões apenas reordenam itens. Declare cobertura parcial e preserve questões sem assunto como pendentes de classificação.
- Teste o build e os fluxos de seleção, filtros, frequência, provas e importação quando a mudança afetar essas áreas.

## Testes automatizados

- Toda mudança de código deve ter cobertura automatizada em código. Crie ou atualize os testes do comportamento afetado e execute a suíte correspondente antes de concluir.
- Para cada bug corrigido, adicione um teste de regressão que reproduza o problema. Confirme que o teste falha com o comportamento incorreto e passa com a correção.
- Rode `pnpm --dir frontend test` para a interface e `cargo test --locked --manifest-path backend/Cargo.toml` para a API, conforme a área alterada.
