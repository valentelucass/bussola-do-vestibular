# Bússola do Vestibular

Estudo para vestibulares brasileiros a partir da frequência histórica dos conteúdos nas provas oficiais. Digite o nome da instituição, selecione o vestibular e explore o ranking, o plano e o acervo.

## Rodar localmente

Use Node.js 22 ou superior, pnpm, Rust estável com Cargo e o compilador C da plataforma para a biblioteca SQLite embarcada. No Windows com Rust MSVC, instale as ferramentas de compilação C++ da Microsoft.

A partir da raiz:

```powershell
pnpm --dir frontend install
pnpm --dir frontend build
cargo run --locked --manifest-path backend/Cargo.toml
```

Abra [http://127.0.0.1:3000](http://127.0.0.1:3000). O servidor Rust serve o build do React e inicializa o SQLite automaticamente.

## Projetos e origens das provas

Crie ou abra um projeto na primeira tela. Dentro dele, escolha **Acervo oficial** ou **Provas enviadas**. Os projetos, seus arquivos e as análises ficam no banco SQLite local.

- **Acervo oficial** preserva a frequência histórica do catálogo da banca. No cabeçalho, abra **Buscar provas oficiais**, escolha a banca e busque por tema, ano ou fase. A busca prioriza relevância e edições recentes e mantém os links de origem. Use **Puxar mais recentes** para guardar automaticamente até quatro anos por fase entre os resultados válidos, ou escolha cadernos individuais. A análise desses arquivos aparece em **Provas oficiais**.
- **Provas enviadas** aceita vários PDFs com texto selecionável ou TXTs UTF-8 de até 12 MB por arquivo. Informe ano e fase do lote e ajuste cada arquivo quando necessário. Quando o sistema identifica questões, o resumo dá acesso à **Frequência dos envios** e ao **Plano dos envios**, com filtros por matéria e fase e acesso aos enunciados. Essas telas usam apenas os arquivos enviados ao projeto, independentemente da banca escolhida no acervo oficial. Questões sem classificação segura continuam visíveis. PDFs escaneados exigem uma versão com texto ou TXT para extrair questões.

A busca de cadernos combina consultas a páginas do acervo da banca, eliminação de URLs repetidas e ordenação por evidência e data. A abordagem usa [last30days-skill](https://github.com/mvanhorn/last30days-skill) como referência. O backend faz as consultas e a análise em Rust.

Para validar o projeto, execute `pnpm --dir frontend test` e `cargo test --locked --manifest-path backend/Cargo.toml`.

Para alterar o frontend com recarga automática, mantenha o backend ativo e execute `pnpm --dir frontend dev` em outro terminal. O Vite usa a API local na porta 3000.

## Organização

| Pasta | Responsabilidade |
| --- | --- |
| `frontend/` | View em React e TypeScript, busca, navegação, filtros, ranking, plano e acervo |
| `backend/` | Controladores HTTP em Axum, modelos, serviço de análise e repositório SQLite |
| `database/` | Migração inicial, dados de referência e banco local `bussola.sqlite3` |

O módulo `backend/src/modules/vestibulares/` reúne as pastas `controllers/`, `models/`, `repositories/` e `services/`. O `exam_controller` recebe as requisições, `SqliteExamRepository` guarda e lê o catálogo, e o `frequency_service` calcula a análise.

O backend aceita `BUSSOLA_DB`, `BUSSOLA_BIND` e `BUSSOLA_FRONTEND` para substituir o caminho do banco, o endereço da API e a pasta do build. O endereço padrão é de uso local.

## Catálogo e regras de análise

- Fuvest usa as quatro primeiras fases publicadas mais recentes e as quatro edições com segunda fase publicada. O segundo dia reúne as disciplinas no caderno geral disponibilizado pela banca. Versões que apenas reordenam as questões contam uma vez.
- PUC-SP tem as quatro últimas aplicações disponíveis no NucVest. O enunciado integral é consultado diretamente no PDF oficial da banca.
- Mackenzie cobre quatro cadernos oficiais localizados para o recorte de Higienópolis, incluindo cadernos de grupos distintos.
- Cada questão tem uma matéria e até um conteúdo principal. Uma questão ainda sem conteúdo entra no total de sua matéria. As questões cuja matéria não pôde ser atribuída aparecem como “Matéria a revisar”.
- A frequência é a contagem do conteúdo dividida pelo total catalogado da matéria com os filtros ativos. A tendência compara anos distintos em que a matéria foi catalogada. Se houver um único ano, a tendência é indeterminada. Lacunas no catálogo ficam visíveis, e a classificação inicial assistida é revisável.
- O plano usa a ordem dentro de cada matéria, com os três primeiros temas na primeira etapa, os três seguintes em reforço e os demais para depois. Questões anuladas, quando sinalizadas no gabarito, permanecem no histórico do conteúdo cobrado.

Fontes do catálogo: [Fuvest](https://www.fuvest.br/acervo-vestibular/), [NucVest](https://www.nucvest.com.br/pucsp/vestibular/2026/inverno/index.html) e [Mackenzie](https://www.mackenzie.br/processos-seletivos/vestibular-graduacao/sao-paulo-higienopolis/pg).

## Adicionar uma instituição

Digite o nome na busca. Para um vestibular ainda ausente, escolha **Adicionar** e importe um JSON com o acervo oficial. O modelo está em `frontend/public/modelo-catalogo.json`. O nome digitado filtra o catálogo. A preparação do arquivo exige identificar os cadernos e conferir a classificação das questões.

Preencha os dados da instituição, a banca, os domínios oficiais e os cadernos. Cada caderno tem ano, edição, fase, título, URL oficial, gabarito opcional e quantidade esperada de itens. Para cada questão use um número único no caderno, página do PDF, matéria, conteúdo principal, enunciado e, quando houver, resposta ou link de correção oficial. Use `label` para a identificação impressa quando ela for diferente do número, como `B01`. As fases e matérias são livres por vestibular. Confira as fontes e registre de preferência as quatro aplicações mais recentes em cada fase.

A importação pela interface cria novos vestibulares. Para atualizar uma instituição, importe o conjunto completo pelo terminal. A troca do catálogo desse vestibular é feita em uma única transação.

```powershell
cargo run --locked --manifest-path backend/Cargo.toml -- import caminho/do/catalogo.json
```

## Referências de design e produto

- [Astryx](https://github.com/meta/astryx) para tokens visuais, superfícies e estados.
- [dashboards-etl](https://github.com/valentelucass/dashboards-etl) para a barra lateral recolhível e com navegação por seção.
- [QuestBank](https://github.com/herissonchaves/questbank) para importação estruturada, matérias e tópicos.
- [Provas Antigas](https://github.com/irissasali-hue/Provas-Antigas) para o vínculo de cada item ao acervo de origem e a revisão de classificações.
