# Continuidade da sessão

## Ponto de partida para a próxima sessão — 08/12/2026

- Estado confirmado: `main` em `6e89772` foi enviado ao GitHub; CI completo passou (execução 48072929327). Produção local respondeu `ok` em `https://127.0.0.1:8443/ready`; frontend `inter-pj-manager-web:git-6e89772` e API `inter-pj-manager-api:git-d2c2324`. A mudança posterior ao commit da API foi apenas no frontend e nos testes/documentação. Migrations já aplicadas foram conferidas por checksum na publicação anterior; houve backup validado antes dela. Escritas bancárias e pagamentos reais estavam desativados.
- Entregue: nomes completos dos funcionários conferidos pelo proprietário, recibo de 13º sem a frase final (linha de identificação mantida), cadastro/edição e solicitação com aprovação independente. O administrador designado aprova; o usuário restrito solicita alterações e não pode fazer Pix.
- Verificações: testes de backend com PostgreSQL descartável, frontend, auditorias e navegador em MOCK passaram; dois cenários que exigem contas extras foram testados separadamente. Não houve homologação bancária ou pagamento real. O último teste de painel no GitHub passou após ajuste responsivo.
- Próximos passos sugeridos, sujeitos à prioridade do proprietário: (1) ativar MFA individual e confirmar o fluxo de cadastro e aprovação; (2) revisar rotina de backup, cópia externa cifrada, alertas e ensaio de restauração em ambiente isolado; (3) se houver interesse em pagamentos reais ou Pix Automático, verificar contrato e escopos atuais do Inter e planejar homologação antes de qualquer habilitação. O proprietário informou que encontrou a movimentação anteriormente procurada no extrato; investigação encerrada.
- Consulta somente leitura posterior confirmou ambos os usuários ativos com perfis e responsáveis corretos, 10 funcionários ativos, nenhuma solicitação pendente e MFA desativado para ambos. Cada pessoa deve habilitar seu próprio autenticador na tela de cadastro de funcionários antes de executar o fluxo de solicitação e aprovação; não foi feita alteração de dados nem teste desse fluxo em produção.
- Verificação de 08/12: timer diário ativo e habilitado; execução das 03:14 concluiu com sucesso. Backup local posterior das 08:28 teve SHA-256 conferido com o manifesto; não foi feito ensaio de restauração nesta verificação. Disco com 53% de uso. A rotina diária não atende à meta proposta de RPO de 1 hora; cópia externa cifrada, alertas, retenção e recuperação atual ensaiada continuam pendentes.
- Os arquivos de funcionários, credenciais e documentação operacional específica permanecem privados e fora do Git. Antes de alterar produção, conferir estado atual, permissões e efeitos; não usar registros históricos abaixo como autorização nem como retrato atual. Em particular, referências anteriores a migrations pendentes refletem fases passadas e não contradizem a conferência de publicação acima.

## Publicação e verificação automática

- Código publicado e implantado localmente após backup validado; todas as migrations do checkout já estavam aplicadas e tinham checksums correspondentes. Serviços e acessos ficaram saudáveis; escritas bancárias e pagamentos reais permaneceram desativados. Arquivos pessoais e cópias operacionais privadas ficaram fora do Git.
- Auditorias Rust e npm passaram após atualização dos lockfiles. Testes Rust com PostgreSQL descartável: 29 passaram, um ignorado por exigir flags separadas, além de dois testes de modos; Clippy, lint, oito Vitest, build e 19 cenários de navegador em MOCK passaram (17 na suíte principal e dois de MFA em execuções separadas).
- A primeira execução do GitHub Actions falhou na etapa combinada de Compose e navegação; backend e frontend passaram. O log detalhado exige autenticação indisponível nesta sessão. Uma pilha MOCK nova reproduziu a etapa com sucesso, inclusive com o Chromium do Playwright. O workflow foi dividido em etapas de inicialização, prontidão e navegação para permitir diagnóstico preciso, sem relaxar as verificações.
- Uma segunda execução confirmou inicialização e prontidão e falhou na navegação. Os cenários foram agrupados por etapa para localizar a falha; a cobertura dos 12 arquivos foi conferida, e o script compartilhado foi validado com um cenário em MOCK. A próxima execução do GitHub deve indicar o grupo afetado.
- A execução seguinte isolou a falha em `painel.spec.ts`; os grupos anteriores passaram. O teste passou localmente. Foi habilitado o reporter de anotações do Playwright no GitHub para expor o erro específico sem depender do acesso aos logs privados.
- A anotação identificou largura de 419 px em janela de 390 px; a largura persistiu mesmo após aguardar. As colunas dos cartões foram ajustadas para permitir redução e quebra de valores grandes, com cenário adicional de fonte maior; a execução seguinte passou no GitHub e o frontend foi publicado.

## Recibos e cadastro de funcionários

- Implementados recibo simples de 13º, cadastro de funcionários com solicitações auditadas, MFA e aprovação independente, perfil restrito sem permissões de Pix e sugestões de nomes sujeitas a conferência. O recibo é gerado para impressão sem registro de pagamento. As alterações foram implantadas localmente; documentação operacional específica da instalação permanece privada.
- Verificados backend em PostgreSQL descartável, frontend, perfis, autenticação, isolamento entre empresas, impressão e acesso local. A sincronização de saldo e extrato foi corrigida para aceitar o formato de data e hora observado na resposta do Inter. A identificação de uma operação relatada como ausente ainda depende de dados adicionais para comparação.
- Na preparação da publicação, as auditorias identificaram vulnerabilidades em dependências; os lockfiles foram atualizados para versões corrigidas. Arquivos de funcionários e cópias operacionais privadas permanecem fora do repositório público.
- Verificações finais da versão: 29 testes Rust passaram, um permaneceu ignorado por requerer flags separadas, e dois testes de modos passaram; Clippy, formatação, oito Vitest, lint, build e auditorias Rust/npm passaram. Na pilha E2E isolada, 17 cenários passaram e dois cenários inicialmente ignorados foram executados separadamente com contas sintéticas e MFA, ambos com sucesso.

## Folha MOCK

- Implementados ajustes manuais, documentos, correção de rascunho e impressão, com testes de backend e cenários de navegação isolados. As migrations 0023–0028 exigem avaliação e autorização antes de aplicação em qualquer instalação de produção.

## Folha MOCK — fechamento em lote

- Criados fechamento transacional por data e ação na visão de equipe, com confirmação dos valores exibidos, comparação SHA-256 do relatório, bloqueio ordenado por funcionário e preservação das quinzenas já fechadas. Alterações concorrentes retornam conflito; repetição idêntica é idempotente. A etapa não aprova nem envia pagamentos e não há reabertura.
- Migration 0022 adicionada apenas para bancos de teste; aplicação em produção exige avaliação e autorização específica. O relatório é limitado a 200 funcionários.
- Teste PostgreSQL direcionado passou para relatório alterado, fechamento concorrente idempotente e preservação de fechamento existente; Clippy, lint, testes unitários do frontend e build passaram. Após o commit `d29bee5` já enviado a `origin/main`, Playwright passou em 5 cenários E2E isolados: interface/acessibilidade, 3 cenários MOCK e relatório/edição/impressão. O frontend foi reconstruído e o teste usou dados sintéticos; nenhuma homologação bancária foi feita.

## Folha MOCK — painel de equipe e relatório

- Implementados painel por data com indicadores, gráfico, tabela e impressão atualizada no servidor; contagens de faltas, desconto, valor e situação distinguem prévia, fechamento e estados MOCK. Nome fictício pode ser corrigido com idempotência, auditoria e controle contra alteração concorrente; histórico salarial permanece separado. Preparação em lote cria apenas solicitações elegíveis de quinzenas fechadas e conserva aprovação individual.
- Validados backend com PostgreSQL descartável (27 testes passaram, 1 ignorado, mais 2 de modos), Clippy, lint, 8 testes Vitest e build. Playwright em pilha E2E isolada passou nos cenários de edição, relatório, preparação em lote e PDF, além dos cenários de folha e acessibilidade desktop/celular; fluxo completo com MFA também passou. Nenhuma homologação bancária.
- Migrations 0020 e 0021 foram aplicadas somente em bancos de teste. A 0020 preenche o nome original dos funcionários existentes; aplicação em produção exige avaliação e autorização específica. Preparação em lote é MOCK, não envia pagamentos, e não fecha quinzenas automaticamente. Contas e funcionários sintéticos criados nos testes permanecem no volume E2E.

## Interface da folha MOCK

- Redesenhada a página da folha com painel responsivo, cadastro expansível, resumo da quinzena, seleção rápida dos dias 05/20, histórico de lançamentos e progresso do pagamento. O cartão do funcionário considera o histórico salarial para a data selecionada. Mensagens de erro do pagamento ficam próximas à prévia.
- Validado: lint, 8 testes Vitest, build e Playwright no ambiente E2E isolado. Passaram o fluxo completo com MFA e os três cenários anteriores da folha; o teste novo verificou seleção rápida, ausência de transbordamento em celular e axe em desktop e modo escuro no celular. Conferida visualmente a tela em desktop e celular. Apenas dados sintéticos foram usados; a stack E2E foi encerrada após os testes.

## Folha MOCK — validação do fluxo completo

- Fluxo de cadastro, lançamento, fechamento, solicitação, aprovação independente, agendamento e liquidação simulada passou em Playwright com administradores e MFA sintéticos separados, na stack E2E isolada. Os três cenários anteriores da folha também passaram. `folha-fluxo.spec.ts` exige `E2E_FOLHA_USERS` com três contas novas; sem essa variável o cenário é ignorado, conforme `docs/desenvolvimento.md`.
- Suíte geral Playwright: 11 passaram, 1 ignorado por não receber as contas adicionais e 1 falhou no login em recebimentos; os quatro testes do arquivo de recebimentos passaram na repetição. A causa do erro pontual de login não foi confirmada. O artefato temporário desse erro continha a senha sintética E2E; foi sanitizado e restrito a modo 600. A senha apareceu na saída da ferramenta desta sessão e deve ser considerada exposta no contexto da sessão.
- Suíte Rust com PostgreSQL descartável: 27 passaram, 1 ignorado, mais 2 testes de modos; acrescentados testes de concorrência entre fechamento e lançamento e isolamento entre empresas. `cargo fmt --check`, Clippy, `cargo audit`, lint, `npm audit`, 8 testes Vitest e build passaram. A suíte ignorada depende de flags separadas de envio simulado e não foi executada nesta validação. Nenhuma homologação bancária foi realizada.
- Limitações operacionais: somente dados sintéticos, sem integração bancária; a simulação não representa crédito. Não há reabertura de fechamento ou ajuste posterior. Migrations 0017–0019 foram aplicadas somente em bancos de teste; sua aplicação em produção exige autorização específica. Contas sintéticas adicionais e dados de teste foram criados no volume E2E e preservados.

## Folha MOCK — liquidação simulada

- Migration 0019, endpoint e interface registram `LIQUIDADO_MOCK` manualmente após agendamento fictício, com MFA, auditoria e idempotência. Simulação aceita qualquer data e não representa crédito bancário. Repetições de aprovação e agendamento preservam o estado liquidado.
- Validações: `cargo test --locked --features testes-postgres` em banco descartável (27 passaram, 1 ignorado e 2 testes de modos); teste direcionado repetido após ampliar os cenários de MFA inválido e repetição das etapas; Clippy com todos os alvos/recursos, lint, 8 testes e build frontend passaram. Não houve teste em navegador.
- Permanecem pendentes teste em navegador, casos ampliados de concorrência e revisão de segurança. As migrations 0017–0019 não foram aplicadas à produção; a inicialização da API as aplicaria e exige autorização específica. Não houve homologação bancária.

## Folha MOCK — solicitação e aprovação

- Migration 0018 cria solicitação por fechamento; chave fictícia é gerada do UUID e não recebe dados bancários. Outro ADMIN aprova com MFA, idempotência e auditoria. Após aprovação, ADMIN pode registrar agendamento MOCK com MFA. A tela consulta e executa o fluxo; resposta afirma ausência de envio e agendamento bancário. Valor positivo limitado a R$ 100.000,00.
- Testados em PostgreSQL descartável: `cargo test --locked --features testes-postgres` (27 passaram, 1 ignorado, mais 2 testes de modos); criação concorrente idempotente, autoaprovação negada, MFA inválido, aprovação e agendamento idempotentes, sem efeito bancário. Clippy com todos os alvos/recursos, lint e build frontend passaram; Vitest passou 8 testes. Não houve validação em navegador.
- Permanecem pendentes liquidação simulada, teste de interface em navegador, casos ampliados de concorrência e revisão de segurança. As migrations 0017 e 0018 não foram aplicadas à produção e exigem autorização específica. Não houve homologação bancária.

## Folha MOCK — fechamento

- Criada migration 0017 e rotas de fechamento e consulta por funcionário/data. O fechamento grava os valores do servidor, com auditoria e idempotência; bloqueia criação e cancelamento no período e mudanças salariais que afetariam fechamento. Não há reabertura ou ajuste posterior. A tela permite fechar e consultar valores fictícios.
- `cargo test --locked --features testes-postgres sessoes_permissoes_e_segregacao` passou em PostgreSQL descartável, cobrindo fechamento concorrente com a mesma chave, leitura do valor, conflito com outra chave, lançamento tardio e cancelamento. Clippy com todos os recursos, lint frontend e oito testes Vitest passaram; build frontend executado em diretório temporário.
- Permanecem pendentes chave Pix fictícia, vínculo com pagamentos e aprovação separada, testes mais amplos de concorrência e revisão de segurança. Não há autorização de pagamento real. A migration não foi aplicada a produção e requer autorização específica.

## Folha MOCK — prévia no servidor

- A interface oculta a prévia anterior enquanto uma nova consulta está em andamento ou falha. Teste PostgreSQL direcionado ampliado para RBAC e limites do período 21–05, incluindo a exclusão do dia 06; passou em banco descartável. Lint frontend passou.
- Acrescentada rota de prévia por funcionário e data, calculada no servidor em centavos, e conectada à tela; alterações de lançamentos e salários invalidam a consulta. A simulação sem funcionário continua local.
- Validados: `cargo test --locked --bin inter-pj-manager` (25 testes); `cargo test --locked --features testes-postgres sessoes_permissoes_e_segregacao` em PostgreSQL descartável em loopback (1 teste); Clippy com todos os alvos e recursos; lint, 8 testes e build do frontend. Build e testes usaram diretórios temporários devido a artefatos preexistentes sem permissão de escrita. Não houve homologação bancária.
- Pendente concluir fechamento transacional imutável, política de lançamentos após fechamento, chave Pix fictícia e vínculo com aprovação e agendamento MOCK; integração real depende de contrato, homologação e autorização. Não tratar a prévia como folha pronta para uso real.

## Folha MOCK — histórico salarial

- Criados histórico de alterações salariais e seleção do salário vigente na prévia. Alterações são auditadas, idempotentes, restritas a ADMIN e à empresa, e só podem começar em pagamentos futuros (05 ou 20, comparação pela data UTC). O salário inicial permanece no cadastro. Alterações salariais não podem ser editadas ou canceladas nesta versão.
- Migration 0016 e teste PostgreSQL direcionado executados somente em banco descartável; concorrência, repetição, conflitos e segregação validados. Frontend testado com 8 testes, lint e build; não houve teste de navegador. Permanecem pendentes fechamento imutável, lançamentos posteriores, vínculo com pagamentos e revisão completa. Não houve aplicação à instância Inter.

## Folha MOCK — cancelamento e faltas

- Implementados cancelamento auditado com chave idempotente, histórico de lançamentos cancelados, exclusão da prévia e bloqueio de faltas ativas duplicadas; para correção, cancelar e recriar. A migration 0015, previamente não rastreada, foi ajustada para vínculo composto entre empresa e lançamento. Sua aplicação em bases existentes exige checar duplicatas e obter autorizações aplicáveis; não foi aplicada à instância Inter.
- Teste PostgreSQL direcionado `cargo test --locked --offline --features testes-postgres sessoes_permissoes_e_segregacao` passou e cobre repetição concorrente de cancelamento, conflito, auditoria, recriação e segregação. `cargo clippy --locked --offline --all-targets --all-features -- -D warnings`, `cargo fmt`, frontend lint, 7 testes e build passaram. Não houve teste de navegador do novo fluxo. Continuam pendentes histórico salarial, fechamento imutável, tratamento de lançamentos posteriores e integração com pagamentos MOCK.

## Continuação — 26/11/2026

- Acrescentado teste PostgreSQL para negar as quatro operações da folha a usuário sem ADMIN e verificar que ADMIN não lista funcionários nem lançamentos de outra empresa e não cria lançamento para funcionário externo. O cenário `sessoes_permissoes_e_segregacao` passou em PostgreSQL descartável em loopback; `cargo fmt --check` e `git diff --check` passaram.
- A migration local não rastreada `0015_mock_folha_cancelamento.sql` já existia ao iniciar a sessão e foi preservada; foi carregada apenas no banco descartável vazio como parte do teste. Sua aplicação em banco existente, a implementação de cancelamento e os demais passos da folha continuam pendentes. A migration contém índice único que falha se já houver faltas duplicadas; não aplicá-la sem avaliar os dados e as autorizações necessárias.

## Retomada prioritária — 26/11/2026

O proprietário pediu continuidade mais ágil, sem refazer etapas concluídas. Na próxima conversa, ler este resumo e conferir o checkout; seguir diretamente com o trabalho solicitado, usando as seções antigas apenas como histórico. Não interpretar pendências como autorização para produção ou pagamentos reais.

- **Objetivo atual:** concluir o módulo de folha em MOCK, com salário mensal definido pelo proprietário, 50% nos dias 05 e 20, faltas injustificadas equivalentes a salário/30, produção extra informada e adiantamentos. Períodos: dia 06–20 para pagamento no dia 20; dia 21–05 para pagamento no dia 05. Sem cálculo de INSS/IRPF.
- **O que existe:** prévia e cadastro persistente de funcionários e lançamentos fictícios; rotas restritas a ADMIN, isolamento por empresa, auditoria e idempotência; testes sintéticos. A aprovação e agendamento Pix ainda não estão ligados à folha.
- **Próxima sequência concreta:** fechamento imutável com controle de concorrência/idempotência, incluindo tratamento de lançamentos posteriores; chave Pix fictícia, vínculo com solicitações de pagamento e aprovação separada; testes integrados e revisão de segurança. Histórico salarial, segregação/RBAC e cancelamento foram desenvolvidos conforme registros acima.
- **Limitações:** prévia no navegador não é folha fechada; não usar dados reais. Não há pagamento real, INSS ou IRPF. A diária é arredondada ao centavo mais próximo e o centavo excedente da divisão do salário vai para dia 05; confirmar essas convenções com o proprietário/contabilidade para uso real.
- **Estado local verificado:** MOCK em `http://127.0.0.1:18080`, conta `admin@e2e.local` e senha no arquivo privado `secrets/e2e/admin`. Banco E2E tem migration 0014 aplicada. Instância de leitura do Inter é separada em `https://127.0.0.1:8443`; inspeção de 26/11 constatou migrations até 0011 nela, apesar de relatos históricos diferentes abaixo. Não reiniciar seu backend com código novo: isso aplicaria migrations 0012–0014 e exige autorização específica prévia e backup.
- **Escopo bancário:** o proprietário quer aprovar antes de qualquer crédito; aprovação local deve preceder envio e ser feita por pessoa diferente do preparador. Conferir capacidade de agendamento Pix por chave, eventual aprovação no Inter e estados de pagamento no contrato oficial antes de implementar integração externa. O piloto real tem limite de R$ 0,01 e permanece sem homologação e sem autorização de transação real.
- **Arquivo local pré-existente:** `docs/INSTALACAO_OUTRA_ESTACAO.md` estava não rastreado antes desta sessão e contém detalhes internos; foi preservado fora do commit de consolidação.
- **Verificações da consolidação:** `cargo fmt --check`, Clippy com todos os alvos e recursos, `cargo test --locked --features testes-postgres` (27 passaram, um teste de envio simulado ignorado, mais 2 testes de modos), lint, 7 testes unitários e build do frontend, e Playwright completo (12/12) passaram. PostgreSQL descartável em tmpfs foi encerrado; não houve homologação bancária.

## Planejamento de pagamentos de funcionários — 26/11/2026

- Criadas rotas e tela MOCK para cadastrar funcionários e lançamentos fictícios com persistência por empresa, acesso ADMIN, auditoria transacional e idempotência. A migration 0014 foi aplicada somente à base isolada E2E. A interface trata repetição sem alterar os dados com a mesma chave durante a sessão da página.
- Verificações: `cargo test --locked` em imagem Rust (25 testes e 2 de modos), `cargo fmt`, lint, 7 testes unitários e build frontend; Playwright `folha-mock.spec.ts` passou 3 cenários de simulação, persistência, autenticação e idempotência. Testes criaram funcionários sintéticos no banco E2E.
- Pendências obrigatórias: validação negativa de segregação multiempresa e RBAC, impedir faltas duplicadas, corrigir/cancelar lançamentos, histórico de salários, fechamento e seus conflitos, chave Pix fictícia, aprovação e vínculo com pagamentos. A prévia não é folha final; não usar dados reais. A migration 0014 também será executada na inicialização de outras instâncias que usem o novo backend e requer autorização específica em produção.

- Proprietário solicitou vínculo da folha a Pix agendado com sua aprovação antes do crédito. Inter documenta inclusão e consulta de Pix, mas a capacidade de informar data futura e a mecânica de aprovação para Pix por chave ainda precisam ser verificadas no contrato e homologadas. Nada foi conectado ao banco.
- A migration `0014_mock_folha.sql` foi inicialmente ensaiada em transação revertida e depois aplicada à base MOCK E2E. Sua presença implica alteração de schema na próxima atualização da API em outras instâncias, inclusive em produção, sujeita a autorização específica.

- A tela `Folha MOCK` oferece simulação temporária e cadastros fictícios persistentes; não cadastra chaves Pix nem realiza pagamentos. A divisão de salários com centavo ímpar reserva o restante para o dia 05; diária arredonda ao centavo mais próximo, ambas convenções a validar.

- Proprietário confirmou salários mensais definidos por ele, pagamentos de 50% nos dias 05 e 20, produção extra por valor informado e faltas/adiantamentos descontados na quinzena: 06–20 para dia 20, 21–05 para dia 05. Não calcular INSS ou IRPF.
- Iniciado cálculo em `frontend/src/services/quinzena.ts`: classificação de quinzenas, diária de salário dividido por 30 e prévia com faltas, produção e adiantamentos em centavos. Lançamentos após fechamento seguem pendentes; não há fechamento de folha. Usar dados sintéticos em MOCK; validar regras trabalhistas e controles de dados pessoais antes de uso real. Regras estão em `PROJECT_MEMORY.md`.
- Validação do incremento: `npm test` (7 testes), `npm run lint`, `npm run build -- --outDir /tmp/inter-quizenal-build` e `git diff --check` passaram. Build emite avisos conhecidos da dependência Zod.

## Validação e ajustes MOCK — 26/11/2026

- Corrigido contraste de links/valores positivos e atualizado o fixture E2E de extrato para o contrato detalhado. A interface MOCK foi reconstruída com a correção.
- `cargo fmt --check` e `cargo test --locked` em container Rust passaram (25 testes unitários e 2 de modos); frontend lint, Vitest (2), build e Playwright com Chrome local (9/9, incluindo axe) passaram. O build local usou diretório temporário devido a artefatos anteriores sem permissão de escrita.
- Verificação de login MOCK posterior confirmou HTTP 200 para login e sessão com a conta e o segredo E2E. Testes E2E gravaram dados sintéticos na base isolada.
- A base local da instância de leitura de produção contém migrations 1–7 e 9–11, enquanto o checkout também contém 12 e 13. A atualização do backend executaria essas migrations; requer autorização específica para esse efeito. Nenhuma alteração foi realizada nessa instância.

## MOCK atualizado — 26/11/2026

- A pilha isolada `inter-pj-manager-e2e` foi reconstruída a partir do checkout `main` (`850f653`) e está acessível em `http://127.0.0.1:18080`, com a identidade Brilhe Móveis. O volume E2E existente foi preservado.
- As migrations 0012 e 0013 foram aplicadas com sucesso somente ao banco E2E; serviços saudáveis, `/ready` e título da página verificados. O backend confirma `INTER_ENV=mock`, escritas bancárias e pagamentos reais desabilitados.
- O login E2E é `admin@e2e.local`; a senha permanece no arquivo privado `secrets/e2e/admin`. A tentativa de validar login nesta sessão foi bloqueada pelas permissões de sudo; não foi confirmada após a reconstrução.

## Instalação da outra estação — 25/11/2026

- Docker Engine/Moby 29.9.3 e Docker Compose 5.7.1 foram instalados no Fedora 44; o serviço está habilitado e ativo.
- O motor anterior e suas configurações/dados locais foram removidos. Não há referências textuais restantes ao motor anterior no checkout.
- A configuração `.env` está em MOCK com `ENABLE_BANK_READS=false`, `ENABLE_BANK_WRITES=false` e `ENABLE_REAL_PAYMENTS=false`; os segredos locais estão protegidos e ignorados pelo Git.
- PostgreSQL, bootstrap, API e web estão saudáveis em `http://127.0.0.1:8080`. Login inicial e sessão foram validados sem expor a senha.
- A logo da Brilhe Móveis foi integrada ao frontend como ativo local; o nome exibido do produto é `PJ Manager`. Credenciais Inter não foram transferidas; HTTPS e leitura real permanecem pendentes de autorização e configuração privada.

## Rebranding Brilhe Móveis — 25/11/2026

- Aplicada a identidade visual da Brilhe Móveis no frontend: logo, azul-marinho, laranja e superfícies claras/escuro refinadas.
- O nome exibido foi alterado de `Inter PJ Manager` para `PJ Manager` no título, login, navegação, marca e textos de interface.
- Frontend reconstruído e republicado no Docker; build TypeScript/Vite, logo servida por HTTP 200 e containers saudáveis.

## Produção somente leitura — 25/11/2026

- Após confirmação do proprietário, `.env` foi preparado com `APP_ENV=production`, `INTER_ENV=production`, `ENABLE_BANK_READS=true`, `ENABLE_BANK_WRITES=false` e `ENABLE_REAL_PAYMENTS=false`.
- Quatro arquivos mTLS foram transferidos por SSH com host key confirmada e montados no container com leitura pelo UID 65532. Empresa é a nova do banco; `INTER_ACCOUNT_ID` é UUID novo e estável.
- Criado proxy TLS local em `https://127.0.0.1:8443` com certificado autoassinado para loopback. O frontend não publica mais HTTP diretamente; o certificado precisa ser confiado manualmente no navegador local.
- Consulta autorizada `verificar-acesso-saldo` ao Inter terminou com timeout. Nenhum dado bancário foi exibido e nenhuma escrita/transação ocorreu. Acesso local HTTPS, login, sessão e `/ready` retornaram HTTP 200.
- Reteste posterior validou handshake mTLS e OAuth `extrato.read`; `verificar-acesso-saldo` passou e uma sincronização autorizada retornou HTTP 204. O job ficou `CONCLUIDO` e a leitura foi persistida sem executar escritas bancárias.

## Ajuste visual do Pix Automático — 25/11/2026

- Corrigido o formulário da tela para usar o grid visual compartilhado e exibir claramente o botão de criação.
- Ações de consentimento agora têm hierarquia visual distinta para aceitar, recusar e cancelar, com layout responsivo.
- Frontend reconstruído e republicado no Docker; TypeScript/Vite, `/ready` e página local retornaram sucesso. Lint e Vitest locais ficaram pendentes porque `npm ci` sem Docker não concluiu nesta sessão.

## Revisão de segurança e interface — 25/11/2026

- Preparação da integração à `main`: `cargo fmt --check`, `cargo test --locked --features testes-postgres` (23 testes no binário e 2 de modos), Clippy todas as features e Playwright (9/9, incluindo axe) passaram em MOCK; PostgreSQL descartável em tmpfs encerrado. Frontend lint, 2 testes, build e `npm audit`, e `cargo audit` passaram na revisão anterior. `git diff --check` passou para alterações de trabalho; comparação integral com `main` sinaliza somente linha final preservada da migration 0007, necessária ao checksum já aplicado. `origin/main` consultada apontava para 729f83f antes da integração.
- Novo host deve iniciar banco vazio, gerar segredos próprios e receber credenciais bancárias fora do Git; leia `docs/inter.md`. Integração Inter real, HTTPS e operação/backup no novo host não foram homologados nesta validação local.

- Proprietário esclareceu que a outra estação terá banco e instalação novos e usará os arquivos da integração Inter de produção existentes por transferência privada. `docs/inter.md` descreve bootstrap limpo, UUIDs novos, segredos locais, TLS e limites. Sem cópia do banco nem consulta bancária real.
- Cópia isolada de arquivos versionados e alterações atuais em `.tools/clean-install-check` iniciou com `iniciar.sh` no projeto `inter-pj-clean-check`, porta loopback 18081 e MOCK: prontidão OK, 10 migrations sem falha, uma empresa, login inicial e sessão OK. Pilha parada preservando volume e arquivos sintéticos; nenhuma instalação de produção foi iniciada. Não é clone da main remota e não valida HTTPS, credenciais reais ou homologação.

- Em 25/11/2026, após autorização específica, aplicadas ao PostgreSQL local de produção do projeto `inter-pj-manager` as migrations 6, 7, 9, 10 e 11 pela imagem candidata ensaiada. Conferido: versões 1–7, 9, 10 e 11 registradas, nenhuma falha e uma empresa. Foi feito backup imediatamente antes, com SHA-256 e permissões 600 conferidos; não houve restauração sobre produção.
- Inicialmente a URL HTTPS local retornava 502: o proxy apontava para 127.0.0.1:8080 enquanto o frontend existente publica em ENDERECO_LOCAL_ANTERIOR:8080. A pedido do proprietário, ajustado `.tools/local-tls/nginx.conf` para o frontend existente, validado `nginx -t` e recarregado; `https://127.0.0.1:8443/ready` retornou 200. Arquivo local ignorado pelo Git; o endereço de destino é específico desta máquina.
- Primeira tentativa do comando de migration não iniciou porque `secrets/mfa_key` não existe nesta instalação; o overlay temporário foi ajustado para montar apenas `db_app`, suficiente para `migrate`. A API existente não foi substituída nem reiniciada. A nova versão da API ainda exige chave MFA persistente e protegida e validação antes de qualquer implantação; não gerar ou substituir chave sem avaliar dados MFA existentes.
- Após a operação a API existente mantém `APP_ENV=production`, `INTER_ENV=production`, `ENABLE_BANK_WRITES=false` e `ENABLE_REAL_PAYMENTS=false`; timer de backup ativo. Não houve transação real, deploy de aplicativo, merge ou push.

- Preparada imagem local `inter-pj-manager-migration-candidate:local`, ID `sha256:b98129f4033c1e8f2a1f20f5446174e9b13bec0f8b71f7ed30fb8c57ac33a9ec`, compilada do checkout; migrador dessa imagem aplicou com sucesso as migrations 6, 7, 9, 10 e 11 em segunda restauração temporária sem rede/tmpfs, com 10 versões bem-sucedidas e uma empresa preservada. A cópia foi descartada; ACLs reais não foram reproduzidas.
- Overlay local ignorado `.tools/inter-pj-backup/migracao-candidata.yml` seleciona a imagem candidata e MOCK apenas para o processo `migrate`, com escritas/pagamentos bancários desabilitados; validação Compose confirmou o projeto `inter-pj-manager` e `postgresql://manager@db:5432/manager`. O segredo DB montado na API existente aponta para `secrets/db_app`. O arquivo de leitura de produção isolado não define todos os UUIDs requeridos pelo overlay Inter; não presumir que o Compose Inter possa reiniciar a aplicação.
- Não executar a operação no banco real sem aprovação específica. Preparar backup atualizado e conferir novamente imagem, destino, checksum e versões imediatamente antes de eventual execução; o migrador SQLx opera no schema existente e pode causar locks ou êxito parcial entre versões. Não há autorização para deploy nem rollback/restauração sobre produção.

- Ensaio de atualização: backup local de produção validado por SHA-256 e restaurado em PostgreSQL temporário sem rede/tmpfs, com `--no-owner --no-privileges`. Executado migrador da imagem E2E exclusivamente contra a cópia: versões 6, 7, 9, 10 e 11 aplicadas; repetição passou; versões 1–7 e 9–11 registradas sem falhas, uma empresa preservada. Arquivos de migration na imagem são idênticos aos do checkout. Container temporário encerrado.
- A operação não verificou ACLs reais, tempo de bloqueio ou impacto no ambiente real; backup foi capturado antes do ensaio. Produção e a instância de leitura não foram modificadas. Migrations em produção e publicação ainda exigem autorização específica sobre comandos e efeitos concretos; autorização genérica não é suficiente pelas instruções aplicáveis.

- Ensaio adicional em 25/11/2026: SHA-256 do dump gerado pelo serviço confirmado e restaurado em container PostgreSQL temporário sem rede, com armazenamento em tmpfs; havia uma empresa e cinco migrations bem-sucedidas (versões 1–5). Utilizou `--no-owner --no-privileges`, sem validar ACLs ou RTO. A instância temporária foi encerrada e o manifesto foi atualizado com o resultado. Nenhum dado da instância de produção foi alterado.
- A branch atual contém migrations 6, 7, 9, 10 e 11 ausentes do dump de produção; como bootstrap e API aplicam migrations, qualquer implantação dessa versão na base de produção requer plano e autorização específicos. Sem concluir que produção está pronta.

- A pedido explícito do proprietário, instalado e habilitado nesta máquina `inter-pj-manager-backup.timer` para a base local do projeto `inter-pj-manager` (INTER_ENV=production; escritas e pagamentos false), volume `inter-pj-manager_pg_data`. Executa às 03:00 no fuso local com atraso aleatório de até 15 minutos; próxima ocorrência observada 26/11/2026 03:11:24 -03.
- Serviço systemd executado manualmente com sucesso, além de teste direto: ambos criaram dumps locais protegidos. SHA-256 e modo 600 do dump/manifesto criado pelo serviço conferidos; catálogo validado pelo script, sem ensaio de restauração deste dump. O timer está enabled/active. Nenhuma restauração ou escrita nos dados de produção foi executada.
- Unidade root executa scripts no checkout local; preservar controle de acesso ao checkout e revisar alterações nesses scripts. AppArmor já constava failed no systemd antes da instalação; nenhuma mudança nesse serviço. RPO de 1 h, armazenamento externo cifrado, retenção e alerta permanecem pendentes.

- Backup diário preparado em `infrastructure/systemd/` e `infrastructure/scripts/backup-diario.sh`, com projeto/Compose explícitos, flock e timer 03:00 local; não instalado nem ativado. E2E isolado gerou dois backups sintéticos válidos com manifesto; nenhum arquivo anterior foi excluído. O destino real para ativação foi perguntado ao proprietário. Backup diário não cumpre RPO proposto de 1 h.
- `systemd-analyze calendar` aceitou o agendamento; `systemd-analyze verify` no ambiente local não confirmou a unidade porque o caminho modelo `/opt/inter-pj-manager` ainda não existe e houve avisos/permissões de unidades do host. Validar unidade no destino após ajustar caminhos.
- Auditoria automatizada axe-core adicionada ao Playwright e executada nas telas principais, erros de login, navegação móvel, tema escuro e formulários expandidos: sem violações nas regras WCAG verificadas. Frontend lint, 2 testes e build passaram; `npm audit` completo encontrou zero vulnerabilidades; `cargo audit` verificou 277 dependências sem avisos. Tecnologia assistiva e testes com usuários permanecem pendentes.
- `docs/seguranca.md` registra controles examinados e lacunas de produção; não houve alteração ou consulta a dados de produção.

- Revisão visual de desktop e celular: filtros de contas passam a ocupar toda a largura no celular; feedback foi deslocado para o início da tela e lembretes atualizam a consulta. Navegação move o foco ao conteúdo; login associa erros aos campos; gráfico tem descrição textual. Capturas contêm apenas dados sintéticos e permanecem em artefatos ignorados.
- Preparação Git/produção: Compose agora publica em loopback por padrão, CI cria chave MFA e configura bind explícito, e origem HTTPS de produção é validada antes de conectar ao banco/migrations. `docs/operacao.md` lista dependências de liberação. Nenhum segredo/backup/artefato identificado entre caminhos versionados.
- Validações desta continuação: frontend lint, 2 testes e build; Playwright 8/8; backend fmt, 21 testes unitários, 2 testes de modos e Clippy todas as features; `npm audit --omit=dev` sem vulnerabilidades; `docker compose config` confirmou MOCK, loopback e escritas desativadas. Auditoria completa de acessibilidade, homologação bancária e condições operacionais de produção seguem pendentes.
- Branch atual `feat/mfa-aprovacao-mock-fases-5-6`; `main` local continua no commit anterior. Não houve commit, merge, push ou operação de produção nesta revisão.

- CSV financeiro MOCK neutraliza fórmulas e limita exportação a 10.000 linhas; erro 413 orienta reduzir período. Login de conta bloqueada responde genericamente após Argon2 fictício; bloqueio por conta ainda permite indisponibilidade e o proxy já limita por endereço.
- Interface recebeu navegação móvel recolhível, link para conteúdo, formulários em grade, classificações e recorrências recolhíveis, identificação específica de SANDBOX e período demonstrativo derivado dos dados. Formulários de lançamento e recorrência preservam entrada em falha.
- Verificados em contêiner: `cargo fmt --check`, `cargo test --locked` (21 unitários e 1 de modos), `cargo clippy --locked --all-targets --all-features -- -D warnings`; frontend `npm run lint`, `npm test` (2 testes) e `npm run build`. Build mantém avisos conhecidos do Rollup/Zod. `git diff --check` passou.
- Continuação: `cargo test --locked --features testes-postgres` passou (23 testes no binário e 1 de modos) em PostgreSQL descartável, incluindo CSV com fórmula, limite de 10.000 linhas e bloqueio de login. O container descartável foi encerrado.
- Pilha E2E MOCK reconstruída em loopback preservando volume: Playwright passou 8/8; teste do painel repetido com sucesso após acrescentar falha simulada que verifica preservação dos campos. A suíte verificou navegação móvel e largura de 390 px; inspeção visual detalhada e auditoria abrangente de acessibilidade permanecem pendentes. Os ensaios gravaram dados sintéticos na base E2E.
- A consulta SANDBOX anterior permanece não commitada e sem homologação.

## Pix Automático MOCK — 25/11/2026

- O proprietário informou que a empresa é elegível. Isso ainda não foi verificado pelo Inter. A matriz registra escopos e endpoints oficiais existentes e as pendências de credenciais/homologação.
- Implementado fluxo local MOCK para solicitar autorização, simular aceite/recusa, criar cobranças por competência idempotente e simular liquidação. Migration `0011_mock_pix_automatico.sql`; módulo backend isolado; tela própria visível apenas em MOCK.
- Todas as rotas resolvem a empresa da sessão, aplicam RBAC e guard de origem; alterações e auditoria transacionárias. Valores são centavos inteiros. Não há CPF/CNPJ, dados bancários, webhook externo ou chamada/transferência bancária neste MVP.
- Refinado o ciclo MOCK: decisões de consentimento repetidas retornam o mesmo estado; cancelamento cobre solicitações pendentes e autorizações ativas; retries de criação de cobrança e liquidação retornam os mesmos registros/IDs sem duplicar auditoria. Decisões divergentes continuam conflitantes.
- Validações após os refinamentos: Rust fmt, 19 testes unitários + 1 teste de modos, Clippy sem warnings; frontend lint, 2 testes unitários e build. A suíte Playwright completa passou (8/8), inclusive consentimento, cobrança, retries, liquidação e cancelamento.
- Migration 0011 aplicada pelo bootstrap à stack MOCK E2E isolada. Deploy local em `http://127.0.0.1:18080` saudável (`/ready=ok`); web presa a loopback. Volume mantido e migration 0007/checksum preservados. A bateria E2E deixou registros fictícios nesse volume; não removidos. Stack de leitura configurada à parte não foi alterada.
- Próximo passo externo: validar scopes e credenciais Pix Automático com Inter e executar homologação oficial de consentimentos, cobranças e callbacks no sandbox. Nenhuma operação bancária real ocorreu; Fase 7 continua excluída.
- Refinamento documental do contrato oficial: separar `rec` → `solicrec` → `cobr`, estados e webhooks. O MOCK não captura CPF/CNPJ/conta e usa UUIDs internos, portanto não é interoperável com IDs/payloads Inter. Antes de integração externa falta definir minimização/consentimento/armazenamento de dados pessoais e provisionar scopes/certificados de SANDBOX; não presumir a presença deles.
- Verificação de presença, sem ler valores: `secrets/inter/sandbox/{client_id,client_secret,cert.pem,key.pem}` não existiam no checkout. Implementada consulta individual SANDBOX `GET /pix/v2/rec/{idRec}`, exposta via POST interno autenticado, com `rec.read`, cache isolado, vínculo da empresa, validação de ID/status e tratamento HTTP 404 para recorrência ausente. `cargo test --locked`: 20 testes unitários + 1 de modos; Clippy todas as features sem warnings; testes da consulta usam servidor local sintético. Falta homologação Inter, além da implementação externa de criação, consentimento, cobranças e callbacks.
- Revisão adicional do schema oficial encontrou divergência entre `required` (CPF e CNPJ) e descrição/`oneOf` (CPF ou CNPJ) para devedor e dados bancários; exemplos numéricos também podem perder zeros à esquerda. Registrado na matriz para confirmação no sandbox. A ausência de credenciais não impede desenvolver adapters locais, mas impede homologação oficial; o fluxo de escrita ainda não foi implementado.

## Deploy local da branch — 25/11/2026

- Reconstruída a stack `inter-pj-manager-e2e` em MOCK com o código da branch, mantendo o volume PostgreSQL existente. API e frontend saudáveis; `/ready` respondeu `ok` em `http://127.0.0.1:18080`.
- O primeiro bootstrap recusou a migration 0007 porque o volume E2E já tinha o checksum da versão anteriormente aplicada. Comparação SHA-384 confirmou que o checksum registrado corresponde ao arquivo SQL com uma linha vazia final; esse byte foi preservado para não reescrever histórico de migration. Depois, bootstrap iniciou e SQLx confirmou versões 7, 9 e 10 com `success=true`.
- A publicação Compose estava vinculada a `ENDERECO_LOCAL_ANTERIOR`; tornou-se configurável por `APP_BIND_ADDRESS` e o frontend foi recriado em `127.0.0.1:18080`. Nenhuma porta foi exposta em interface de rede externa. Stack local configurada para leitura de produção não foi alterada.
- A migration 0007 tem uma linha vazia final intencional para manter o checksum do volume E2E existente; `git diff --check` pode sinalizá-la. Não altere nem reformate a migration após aplicação. Segredos e dados sintéticos seguem apenas em `secrets/e2e/` e no volume E2E ignorado pelo Git.

## Retomada final — MFA e aprovações MOCK — 25/11/2026

- Implementados endpoints TOTP de status, início, confirmação e desativação; segredos ficam cifrados em `user_mfa_credentials`, com expiração do cadastro, confirmação de senha, bloqueio por falhas e rejeição de replay.
- Implementada rota MOCK de aprovação de intenções Pix. Exige perfil elegível, aprovador diferente do autor, intenção em revisão, limite de R$ 100.000, código MFA e UUID idempotente. Consumo MFA, decisão e auditoria compartilham transação; resposta confirma que nenhum envio bancário foi realizado.
- Frontend da tela de pagamentos oferece cadastro por QR, confirmação/desativação TOTP e aprovação. Compose injeta chave dedicada; scripts de início MOCK geram chave se ausente. Documentação de API, desenvolvimento, operação e plano foi atualizada; memória registra o requisito de preservar a chave.
- Validações finais após o incremento: `cargo fmt --all -- --check`; `cargo test --locked --features testes-postgres` (20 testes no binário e 1 de modos); `cargo clippy --locked --all-targets --all-features -- -D warnings`; `cargo build --locked --release`; `cargo audit` (277 dependências, sem avisos); frontend `npm run lint`, `npm test -- --run` (2 testes), `npm run build`, `npm audit --omit=dev` (0 vulnerabilidades) e Playwright E2E (7/7) passaram. O build emite dois avisos Rollup sobre comentários `@__PURE__` do Zod.
- Exercício integrado MFA/aprovação na stack E2E: cadastro TOTP, intenção revisada por ADMIN, aprovação por usuário APPROVER distinto, repetição da mesma chave idempotente e rejeição do replay do mesmo TOTP passaram; a resposta confirma `envio_bancario=false`. Migration 0010 aplicada na stack E2E saudável. O ensaio deixou somente usuários/intents sintéticos na base E2E isolada; nenhuma limpeza destrutiva foi feita.
- O PostgreSQL descartável de teste foi encerrado e removido. A stack E2E permaneceu ativa; não houve commit, push, publicação ou ação na stack local de produção.
- Pendências externas: homologação Inter no sandbox com credenciais autorizadas; scopes Pix Automático; decisão de retenção e canal de alertas/armazenamento cifrado externo; definição de licença. Elegibilidade Pix Automático foi informada pelo proprietário, sem confirmação independente do banco. Fase 7 excluída por solicitação.

## Encerramento da Fase 6 — 25/11/2026

- O proprietário retirou explicitamente a Fase 7 do escopo. Fase 6 executada localmente na stack MOCK E2E isolada; a stack local em modo produção somente leitura não foi alterada nem publicada.
- Validações aprovadas: frontend lint, 2 testes unitários, build, audit npm (0 vulnerabilidades de produção), Playwright 7/7; backend fmt, Clippy todas as features, testes normais e PostgreSQL, build release e `cargo audit`; diff, configuração Compose e sintaxe do script de backup.
- Backup E2E e restauração em bancos novos isolados validados: hash/manifesto válidos, uma empresa, 8 migrations sem falha e tabelas recorrentes existentes. Os artefatos permanecem em `backups/`, protegidos e ignorados pelo Git.
- `/metrics`: 401 sem sessão e métricas agregadas para ADMIN. HTTPS local em loopback respondeu 200 e emitiu HSTS e demais cabeçalhos de segurança.
- A validação manual de recorrências encontrou um SELECT de criação com placeholders desalinhados. Correção em `backend/src/financeiro.rs`, imagem E2E recompilada e cenário repetido com sucesso: primeira geração criou 1 lançamento, segunda criou 0, vencimento ajustado para 29/02/2028.
- Restore cronometrado do dump MOCK E2E em banco descartável: 1 s, com SHA-256 conferido, uma empresa, oito migrations sem falhas e tabelas recorrentes. Isso mede somente `createdb` + `pg_restore` nesse conjunto pequeno, não RTO ponta a ponta.
- `docs/operacao.md` agora recomenda agendamento horário do backup com bloqueio de concorrência e alerta para falha/idade acima de 60 minutos como desenho para buscar RPO financeiro de 1 h. O agendamento não foi instalado; cópia externa cifrada e retenção continuam sem definição, portanto a meta não está garantida.
- Metas propostas para planejamento: dados financeiros RTO 4 h/RPO 1 h; aplicação/configuração RTO 8 h/RPO 24 h. Ainda falta comprovação cronometrada e política de backups/retention alinhada. Também falta configurar canal externo de alertas; publicação externa só mediante autorização específica. Sem homologação bancária ou transação real.

## Bateria final solicitada — 25/11/2026

- Backend em contêiner descartável: `cargo fmt --check`, `cargo test --locked` (15 unitários + 1 teste de modos), `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked --features testes-postgres` (17 testes com PostgreSQL descartável) e `cargo build --locked --release` passaram.
- Frontend em contêiner descartável: `npm run lint`, `npm test -- --run` (2 testes), `npm run build` e `npm audit --omit=dev` (0 vulnerabilidades) passaram. Build emitiu os dois avisos conhecidos de comentários `@__PURE__` nas dependências Zod.
- Playwright repetido contra a stack E2E reconstruída: 7/7 passaram. Uma tentativa inicial usou imagem sem Chromium e falhou por falta do executável; a repetição na imagem Playwright correta passou integralmente.
- O primeiro teste backend com feature PostgreSQL foi iniciado sem `TEST_DATABASE_URL` e falhou por ausência de variável; repetido com banco descartável em loopback e URL explícita, passou. O banco temporário foi encerrado e removido.
- Revisão do plano identificou que o projeto inteiro ainda não está concluído: MFA e rota de aprovação da Fase 4 não existem; homologação oficial das operações/callbacks da Fase 3 depende de credenciais; Pix Automático depende de elegibilidade; retenção, armazenamento cifrado externo e canal de alertas não foram configurados. Não declarar conclusão integral.

## Continuação em 25/11/2026 — evidência de backup e aceite operacional

- `infrastructure/scripts/backup.sh` prepara manifesto protegido junto ao dump, com horário UTC, tamanho, SHA-256, validação do catálogo e `restauracao_ensaiada=false`. Hash não substitui restauração. Nenhum backup foi criado nesta alteração.
- `docs/operacao.md` descreve conferência do manifesto e mantém retenção manual, sem exclusão automática.
- `docs/implementation-plan.md` ganhou matriz do aceite da Fase 6 separando evidência local de ensaios/decisões pendentes.
- Não executei o script, testes ou ensaio de recuperação. A verificação do script e do manifesto fica para a bateria final em MOCK; produção permanece fora do escopo.

## Continuação em 25/11/2026 — notificações e retenção

- A tela existente de notificações de recebimento agora mostra a contagem de eventos `ESGOTADO` da página, filtra estados da fila e preserva o reprocessamento manual ADMIN. A consulta já atualiza a cada quatro segundos; não há e-mail/webhook de alerta externo configurado.
- Política operacional esclarece que backups permanecem sob retenção manual até decisão do proprietário baseada em exigências aplicáveis, RPO/RTO e capacidade cifrada. A rotina não apaga nem rotaciona backups automaticamente.
- Segurança atualizada para refletir que `/metrics` exige ADMIN e continua restrito à rede operacional privada.
- Não executei testes nem abri serviços. Ficam pendentes validação final de interface/fila, definição externa de canal de alertas e prazo de retenção, além do ensaio de restauração isolado.

## Continuação em 25/11/2026 — recorrências financeiras MOCK

- Migration 0009 agora inclui regras recorrentes financeiras e ocorrências vinculadas ao lançamento, com FKs compostas por empresa.
- Backend oferece listar/criar regras, pausar/reativar e gerar lançamentos para mês/ano solicitado. A execução é manual, transacional, auditada e idempotente por empresa/regra/competência; datas alvo acima do último dia do mês são ajustadas. Não há agendamento nem integração bancária.
- Tela de contas ganhou cadastro/pausa de regras e ação explícita de geração mensal; invalida as consultas afetadas após sucesso.
- Contrato registrado em `docs/api-interna.md`; plano e memória atualizados.
- Não executei testes nem apliquei migrations, conforme a instrução de guardar a bateria para o final. SQL, concorrência, migrations e comportamento de interface permanecem sem validação executável nesta fatia; validar na bateria final.

## Continuação em 25/11/2026 — classificação financeira e operação

- A tela MOCK de contas agora oferece cadastro de categoria ou centro de custo; após criação, o seletor correspondente é atualizado. Backend já tinha as rotas e mantém os registros por empresa, com auditoria e rejeição de duplicatas.
- O endpoint `/metrics` agora exige sessão autenticada ADMIN, pois é encaminhado pelo NGINX junto às rotas acessíveis pelo navegador.
- `docs/operacao.md` registra responsáveis/canais de alerta, monitoramento da idade do backup, ensaio periódico em banco isolado e necessidade de definir retenção; o script não faz rotação automática.
- `docs/implementation-plan.md` atualiza o estado das fases 5 e 6. A Fase 4 continua pendente de MFA verificável e fluxo de aprovação, com envio externo desabilitado.
- Ainda não executei a bateria final de testes/refinamentos, conforme orientação do proprietário. Próximas etapas: revisar lacunas de implementação restantes no plano e preparar, ao final, validação de migrations/API, testes completos, auditoria, build e E2E isolado.

Atualizado em 24/11/2026. Escopo desta retomada: continuar a Fase 3 com isolamento verificável dos testes E2E, sem deploy, commit ou push. O checkout está em `/home/alessandro/codex/inter`, branch `main`, com commit base `1453433`.

## Preferência operacional vigente

Direcionamento atualizado em 25/11/2026: implementar as fases do projeto e deixar testes de integração, PostgreSQL, contratos, Playwright e refinamentos para a bateria final. Não declarar aceite final até a validação agrupada.

## Bootstrap documental posterior

- Criados `docs/DEVLOG.md`, `docs/ROADMAP.md` e `docs/plans/.gitkeep`; `AGENTS.md` foi complementado com arquitetura e comandos identificados. As alterações anteriores do checkout foram preservadas.
- As verificações e pendências da Fase 3 abaixo são registros anteriores, não foram reexecutadas nesta tarefa documental. Consulte o estado Git atual antes de prosseguir.

## Concluído nesta linha de trabalho

- Fase 4.1 implementada em MOCK: tela e API para criar/listar rascunhos de pagamento Pix, confirmar destinatário/valor e encaminhar para `EM_REVISAO`; nenhuma operação bancária é chamada.

- Fases 1 e 2 constam como implementadas. A leitura real de saldo/extrato foi validada anteriormente com a conta de produção autorizada.
- Fase 3 em MOCK recebeu clientes, solicitação V3, simulação de recebimento Pix, fila persistente, deduplicação e conciliação.
- Corrigido o cliente HTTP para aceitar corpos vazios apenas onde esperado. Respostas sem JSON em operações tipadas agora são falha de contrato.
- Ampliados testes do adapter local para `cob.write`, `boleto-cobranca.write`, `pix.read` e `boleto-cobranca.read`.
- Criada stack Playwright separada por projeto, volume, empresa e segredos E2E. Instruções estão em `docs/desenvolvimento.md`.
- Fechado o caminho de fallback dos testes: Playwright agora exige `E2E_ORIGIN=http://127.0.0.1:18080`, `admin@e2e.local` e senha explícita; o overlay fixa MOCK e bloqueia escritas/pagamentos.
- O cliente HTTP não aceita mais `204` vazio em operações que exigem representação; foi adicionado cenário E2E para esse contrato.
- Sincronização bancária, cujo contrato retorna `204`, foi marcada explicitamente com `allowEmpty`; comandos e documentação usam o projeto Compose fixo `inter-pj-manager-e2e`.
- Provisionamento E2E agora aplica `umask 077` antes da criação e recusa conjunto parcial de segredos.
- A Fase 4.1 passou revisão de segurança sem P0/P1; a validação de DTO de criação/revisão foi confirmada. A limitação de troca de sessão entre abas permanece registrada como P2 de MOCK.
- Atualizados plano, matriz do Inter, API interna, README e documento de continuidade.
- A instância local HTTPS com configuração de produção somente leitura foi restaurada após um E2E ter reutilizado inadvertidamente a base da stack original.

## Ocorrência operacional importante

Na primeira execução do novo E2E, duas linhas de cliente sintéticas foram gravadas na tabela `customers` da base local usada pela instância de leitura de produção. A contagem foi verificada por nome sintético. Não houve exclusão. Sessões criadas pelos testes também podem existir, mas a tabela `user_sessions` não registra data/origem para atribuição segura. Não revogar sessões nem remover clientes sem inspeção e autorização específicas. A instância HTTPS foi restaurada sem nova sincronização e respondeu 200. Escritas e pagamentos bancários permaneceram desativados.

## Arquivos desta alteração de Fase 3

- Backend: `backend/tests/postgres/seguranca.rs`, `backend/src/infrastructure/banking/inter/tests.rs`.
- Frontend: `frontend/src/services/api.ts`, `frontend/src/main.tsx`, `frontend/src/pages/recebimentos.tsx`, `frontend/e2e/recebimentos.spec.ts`.
- Execução: `compose.e2e.yml`.
- Documentação: `README.md`, `docs/api-interna.md`, `docs/continuidade-chatgpt.md`, `docs/desenvolvimento.md`, `docs/implementation-plan.md`, `docs/inter-api-matrix.md`.
- Também alterado por esta tarefa de memória: `AGENTS.md`, `docs/PROJECT_MEMORY.md`, `docs/SESSION_HANDOFF.md`.

## Verificações registradas

- Rust: `cargo fmt --check` e `cargo clippy --locked --all-targets --features testes-postgres -- -D warnings` passaram. Testes PostgreSQL com banco descartável passaram: 13 testes do binário e 1 teste de integração. Testes sem feature passaram: 11 e 1.
- Frontend: Vitest 2 passou, ESLint passou e `npm run build` passou. O build reporta avisos de comentários `@__PURE__` em dependências Zod.
- Playwright: conjunto isolado anterior passou 6 testes; após as correções de isolamento e contrato 204, o conjunto completo precisa ser repetido. O ambiente atual não possui `npm` disponível, portanto essa repetição não foi executada nesta retomada.
- Compose: `docker compose -p inter-pj-manager-e2e -f compose.yml -f compose.e2e.yml config` passou; `git diff --check` passou. `npm run lint/test/build` não pôde ser executado porque o comando `npm` não está instalado neste shell.
- `git diff --check` passou antes da atualização destes arquivos de memória.
- Revisões anteriores encontraram e ajudaram a corrigir o compartilhamento acidental da base e imprecisões menores. A revisão final permanece pendente.

## Estado atual do Git

O trabalho da Fase 3 ainda não foi commitado. As mudanças listadas acima estavam modificadas ou não rastreadas no início desta consolidação. Não fazer commit ou push sem solicitação do usuário. Arquivos locais de produção, certificados e segredos não devem ser lidos em conteúdo nem incluídos no Git.

## Próximos passos

0. Política preparatória da Fase 4.2 adicionada em `backend/src/pagamentos.rs` com teste unitário; a rota de aprovação continua bloqueada até implementação de MFA verificável, persistência/idempotência e revisão de segurança.
1. Repetir o conjunto Playwright completo contra `http://127.0.0.1:18080`, confirmando os sete cenários na stack E2E isolada, quando Node/npm estiver disponível.
2. Conferir a instância em `https://127.0.0.1:8443/ready` e confirmar no container `INTER_ENV=production`, `ENABLE_BANK_READS=true`, `ENABLE_BANK_WRITES=false`, `ENABLE_REAL_PAYMENTS=false`. Não executar sincronização de produção sem pedido explícito.
3. Finalizar Clippy/testes após quaisquer correções, `git diff --check` e conferir que segredos/artefatos E2E continuam ignorados.
4. Revisões independentes confirmaram fechamento dos achados P1/P2 específicos; ainda falta executar Playwright no ambiente com Node/npm disponível e então registrar o resultado funcional.
5. Prosseguir com o próximo escopo somente depois de tratar o aceite restante da Fase 3. Pagamentos da Fase 4 exigem MFA, aprovação separada, idempotência, limites e revisão de segurança.

## Retomada de 24/11/2026

- O checkout estava limpo em `729f83f`; o handoff anterior mencionava alterações não commitadas que já estão incorporadas nesse commit.
- Alterados `backend/src/pagamentos.rs` e `docs/api-interna.md` para registrar a política preparatória de aprovação MOCK.
- `cargo fmt --check` e `cargo test --locked --lib` não foram executados porque `cargo` não está disponível neste shell. Nenhum teste de integração, PostgreSQL, contrato ou Playwright foi executado.

## Retomada de 25/11/2026

- Removidos os perfis locais de `.codex/agents/` e a documentação de multiagentes.
- `.codex/config.toml` agora mantém agentes desabilitados e não impõe modelo; a seleção fica no comando explícito do terminal.
- Atualizados `AGENTS.md` e `docs/PROJECT_MEMORY.md` para remover delegação automática e referências ao modelo anterior.
- Validados `git diff --check` e a leitura da configuração TOML; não foram executados testes de aplicação porque a alteração é somente de configuração/documentação.

## Validação unitária de 25/11/2026

- Com as toolchains locais do checkout, `backend`: `cargo test --locked --bin inter-pj-manager` passou com 14 testes unitários.
- `frontend`: `npm test -- --run` passou com 2 testes em 1 arquivo.
- Não foram executados PostgreSQL, integração, contratos, Playwright, lint ou build; a decisão vigente mantém somente testes unitários durante as próximas fases.

## Retomada adicional de 25/11/2026

- Reavaliada a pendência de cobertura de segregação multiempresa em `recebimentos::worker`: o processamento já seleciona eventos pelo escopo de empresa/conta e consulta/atualiza as tabelas MOCK usando `company_id`; a confirmação externa também consulta cobranças pela empresa e conta da sessão vinculada.
- A evidência negativa correspondente está no teste PostgreSQL `backend/tests/postgres/seguranca.rs`, portanto não foi executado nesta fase por restrição explícita a testes unitários. Nenhuma alteração de lógica foi feita sem poder validar esse fluxo permitido.
- Próximo trabalho de código pode seguir em pagamentos MOCK sem ativar aprovação até haver mecanismo MFA verificável; a pendência de teste multiempresa fica para a validação agrupada final.

## Incremento de pagamentos MOCK — 25/11/2026

- Criada migration `backend/migrations/0007_mock_payment_approvals.sql` para persistir aprovador, instante da decisão e chave idempotente, com FK multiempresa, unicidade da chave por empresa/aprovador, proibição de autoaprovação e exigência de revisão anterior.
- A rota de aprovação permanece fechada porque não há MFA provisionado/verificável no sistema; nenhum envio bancário foi implementado.
- Verificação pendente: somente testes unitários são permitidos durante esta fase, mas a migration exige validação PostgreSQL/integração e será incluída na bateria final. Não foi aplicada a nenhum banco.

## Continuação da Fase 4.2 — 25/11/2026

- A migration registra decisão na própria intenção, com chave idempotente, unicidade por empresa/aprovador/chave, vínculo multiempresa e constraints de autor/revisão.
- `pagamentos.rs` agora testa unitariamente que a política de registro exige revisão anterior, ausência de aprovação prévia, perfil/limite válidos e aprovador distinto.
- A rota continua não registrada no Axum enquanto não houver MFA verificável. Testes unitários executados após a alteração ainda precisam ser registrados abaixo.

## Novo direcionamento — 25/11/2026

- Proprietário orientou executar todas as etapas de implementação do projeto e agrupar testes completos e refinamentos ao final. Isso substitui a restrição anterior de executar somente testes unitários durante as fases.
- Permanecem os limites de não operar produção, não movimentar dinheiro real e não publicar/deployar sem autorização específica.

## Fases 5 e 6 — implementação local em andamento

- Fase 5: criadas migration e rotas MOCK para contas a pagar/receber, baixa/cancelamento com auditoria, resumo por tipo, filtro, CSV e geração idempotente/listagem de lembretes locais para vencimentos de hoje até sete dias.
- Pix Automático não foi implementado: a documentação oficial do Inter condiciona a oferta a CNPJ com pelo menos seis meses e a memória exige confirmar a elegibilidade da empresa.
- Fase 6: `/metrics` retorna prontidão e indicador MOCK, sem dados de negócio; documentação operacional descreve o limite da métrica.
- Fase 4: migration de decisões e invariantes em código/testes unitários existem, mas MFA verificável ainda não foi implementado. A rota de aprovação e qualquer envio permanecem ausentes.
- Verificações direcionadas do incremento: `cargo fmt --check`, `cargo check --locked --offline`, `cargo test --locked --bin inter-pj-manager` (15 passaram), `cargo clippy --locked --offline --bin inter-pj-manager -- -D warnings`, `npm run build`, `npm run lint` e `npm test -- --run` (2 passaram). Build frontend conserva dois avisos Rollup em comentários `@__PURE__` de Zod.
- Pendentes para o encerramento: validar migrations e rotas em PostgreSQL, cenários de API, contratos, Playwright, suíte completa e revisão de segurança. Nenhuma migration foi aplicada a uma base nesta etapa.

## Continuação da Fase 5 — relatório e classificação MOCK

- `mock_financial_items` recebeu vínculos compostos com tabelas específicas de categorias e centros de custo MOCK por empresa.
- Criadas rotas de consulta/criação de categorias e centros, e seletores no formulário. Referências são verificadas pela empresa do usuário.
- O relatório CSV agora é gerado no backend por intervalo de datas de até 366 dias, com filtragem pela empresa da sessão e escape de campos; o download mantém a sessão autenticada.
- Validações direcionadas após o incremento: `cargo fmt --check`, `cargo check --locked --offline`, `cargo clippy --locked --offline --bin inter-pj-manager -- -D warnings`, `cargo test --locked --bin inter-pj-manager` (15 passaram), `npm run build`, `npm run lint` e `npm test -- --run` (2 passaram). Os avisos Rollup de comentários `@__PURE__` em Zod permanecem.
- A validação PostgreSQL das migrations 0007 e 0009 e os testes de API seguem para a bateria final; nenhuma migration foi aplicada.

## Fase 6 — reforço de backup e recuperação

- `infrastructure/scripts/backup.sh` agora falha para dump vazio e verifica catálogo e inclusão da tabela `companies` antes de criar o nome final do backup.
- `docs/operacao.md` reforça que restauração só deve ocorrer em banco novo e isolado e pede confirmação das tabelas `companies` e `_sqlx_migrations`.
- Nenhum backup foi criado e nenhum banco foi criado/restaurado nesta alteração.
- Verificação de shell e teste de backup permanecem pendentes para a validação final; os comandos envolveriam o serviço de banco local, que não foi iniciado.

## Fatos, decisões e pendências

## Extrato detalhado — 25/11/2026

- Piloto Pix por chave de R$ 0,01 publicado em modo preparação. Migration 0013 aplicada após backup com catálogo validado. API e web saudáveis. HTTPS retornou 200 em `/ready`, 401 para a lista sem sessão e 404 no caminho de envio. Zero intenções reais no aceite.
- A tela permite encaminhar para revisão e aprovar com TOTP de outra pessoa. O código de transmissão usa o id persistido e um único POST. O envio requer confirmação do autor com MFA. Um erro após a reserva deixa a intenção bloqueada para reenvio. A consulta usa a referência do banco quando disponível.
- Validação em PostgreSQL descartável e servidor Inter fictício: `cargo test --locked --features testes-postgres` e teste explícito `piloto_pix_duas_pessoas_e_um_unico_envio -- --ignored` passaram, assim como a verificação SQL de restrições. Dois envios concorrentes da mesma intenção geraram um POST simulado. `cargo fmt --check`, Clippy com todos os recursos, lint, Vitest e build do frontend passaram.
- Pendências externas: um só usuário ativo na empresa vinculada. Solicitada indicação do segundo aprovador. Em produção, `manager verificar-acesso-pix` recebeu HTTP 401 no OAuth de `pagamento-pix.read` antes de testar o escopo de escrita. Credenciais de sandbox ausentes nesta instalação. Para a homologação, usar os escopos `pagamento-pix.read` e `pagamento-pix.write` da API Banking. Flags de escrita e envio real desativadas. A confirmação do Pix cabe ao operador.

- O contrato oficial `/banking/v2/extrato/completo` foi ampliado no adapter para preservar id, data de inclusão, operação, título, descrição e documento, sem importar `detalhes` de terceiros.
- `GET /api/extrato` agora retorna esses metadados e resumo do período (quantidade, entradas, saídas e resultado líquido); a tela de Extrato ganhou cartões e colunas correspondentes.
- `backend/migrations/0012_extrato_detalhado.sql` é aditiva; frontend e backend compilaram via `docker compose build`.
- Após autorização, a migration foi renumerada para `0012_extrato_detalhado.sql` e aplicada; API/frontend/TLS estão saudáveis em HTTPS. `ENABLE_PIX_CHARGE_READS=true` foi habilitado para consultas Pix de leitura. `ENABLE_BANK_WRITES=false` e `ENABLE_REAL_PAYMENTS=false` continuam ativos.

- **Fato confirmado:** Compose de produção local estava saudável após restauração, API reportou modo PRODUCTION e sincronização de leitura anterior retornou saldo e extrato sem erro. A URL HTTPS local usa certificado próprio de teste.
- **Decisão do proprietário:** MOCK no desenvolvimento, produção somente leitura, SEFIN fora de escopo, identidade visual da logo apenas no final.
- **Pendente:** sandbox oficial para emissão/consultas/callbacks, limpeza dos dois clientes sintéticos e política sobre sessões cuja origem não pode ser reconstruída, licença do código próprio e revisão final completa.
- **Pendente da Fase 4.1:** validação final da resposta no frontend foi adicionada; permanece como limitação P2 a possibilidade de uma aba antiga tentar retomar um rascunho após troca de sessão. A sessão do backend continua sendo a autoridade de empresa e autor, sem exposição cruzada.
- **Não verificável:** os valores completos usados para estabelecer as credenciais não são necessários à continuidade e foram omitidos. O histórico pode ter informação adicional que não está nos arquivos atuais, portanto o checkout e os documentos oficiais permanecem a fonte para confirmar detalhes.
