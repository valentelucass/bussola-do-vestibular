-- Revisões conferidas pelo enunciado. O rótulo anterior e o trecho esperados
-- limitam a mudança às questões catalogadas nesta revisão.
WITH revisoes (vestibular, caderno, numero, tema_anterior, trecho, tema) AS (
    VALUES
        ('fuvest', '2023-dia-2', 22, 'Brasil República', 'movimento cultural denominado Tropicália', 'Tropicália'),
        ('fuvest', '2024-dia-2', 20, 'Brasil República', 'transição do Império para a República', 'República Velha'),
        ('fuvest', '2024-dia-2', 24, 'Brasil República', 'chamado milagre econômico', 'Ditadura militar'),
        ('fuvest', '2025-dia-2', 21, 'Brasil República', 'durante a ditadura militar', 'Ditadura militar'),
        ('fuvest', '2026-dia-2', 23, 'Brasil República', 'história social dos Estados Unidos', 'Crise de 1929 e Grande Depressão'),
        ('fuvest', '2025-objetiva', 79, 'História antiga e medieval', 'invasões no Império Romano', 'Império Romano'),
        ('fuvest', '2026-dia-2', 22, 'História antiga e medieval', 'autoridade intelectual de um mestre', 'Universidades medievais'),
        ('mackenzie', '2027-1-grupo-1', 51, 'Brasil República', 'Guerra do Contestado', 'República Velha'),
        ('mackenzie', '2027-1-grupo-1', 52, 'Brasil República', 'Departamento de Estado ao Embaixador', 'Ditadura militar'),
        ('mackenzie', '2027-1-grupo-2', 52, 'Brasil República', 'Plano de Metas durante o período JK', 'Governo Juscelino Kubitschek'),
        ('mackenzie', '2026-1-vestibular-2', 53, 'Brasil República', 'no contexto da ditadura militar brasileira', 'Tropicália'),
        ('fuvest', '2024-dia-1', 4, 'Gramática e sintaxe', 'classe e gênero gramaticais', 'Gramática'),
        ('fuvest', '2025-objetiva', 3, 'Gramática e sintaxe', 'posposição do adjunto adverbial', 'Gramática'),
        ('fuvest', '2025-objetiva', 38, 'Gramática e sintaxe', 'a dor expressa no poema', 'Figuras de linguagem'),
        ('fuvest', '2025-objetiva', 66, 'Gramática e sintaxe', 'faz uso da voz passiva', 'Gramática'),
        ('fuvest', '2026-dia-1', 5, 'Gramática e sintaxe', 'formados morfologicamente os adjetivos', 'Formação de palavras'),
        ('mackenzie', '2026-2', 6, 'Gramática e sintaxe', 'sujeito sintático indeterminado', 'Gramática'),
        ('fuvest', '2025-objetiva', 59, 'Termologia e termodinâmica', 'coeficiente de expansão linear', 'Dilatação térmica'),
        ('fuvest', '2026-objetiva', 71, 'Termologia e termodinâmica', 'gema cremosa e uma clara firme', 'Calorimetria'),
        ('fuvest', '2025-objetiva', 22, 'Ondas e óptica', 'reflexão interna total', 'Óptica'),
        ('fuvest', '2026-objetiva', 77, 'Ondas e óptica', 'velocidade do som no ar', 'Acústica'),
        ('fuvest', '2026-objetiva', 65, 'Microbiologia e parasitologia', 'Qdenga', 'Vacinação'),
        ('fuvest', '2026-dia-2', 15, 'Relevo e hidrografia', 'serviços ecossistêmicos', 'Manguezais'),
        ('fuvest', '2026-objetiva', 29, 'Espaço agrário e energia', 'mercado de carbono foi formalizado', 'Mercado de carbono'),
        ('fuvest', '2026-dia-2', 25, 'Probabilidade e combinatória', 'palíndromo', 'Probabilidade'),
        ('fuvest', '2026-dia-2', 30, 'Funções e equações', 'função real modular', 'Função modular'),
        ('fuvest', '2026-dia-2', 34, 'Cinética e termoquímica', 'Entalpia de formação do ácido láctico', 'Termoquímica'),
        ('fuvest', '2025-objetiva', 7, 'Ética e filosofia política', 'Falácias são argumentos', 'Lógica e falácias'),
        ('fuvest', '2025-objetiva', 40, 'Cultura, cidadania e desigualdade', 'igualdade de gênero', 'Desigualdade de gênero')
)
UPDATE questions AS q
SET topic = r.tema
FROM papers AS p
JOIN revisoes AS r ON p.exam_slug = r.vestibular AND p.code = r.caderno
WHERE q.paper_id = p.id
    AND q.number = r.numero
    AND q.topic = r.tema_anterior
    AND instr(q.statement, r.trecho) > 0;
