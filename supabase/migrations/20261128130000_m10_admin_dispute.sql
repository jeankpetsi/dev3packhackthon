-- M10 — Administration et contestation (BF-020, BF-021)

alter table public.audit_events add column if not exists details jsonb;
-- Tables pour signalements, annotations, et extensions admin

-- Signalements de verdicts (BF-021)
CREATE TABLE IF NOT EXISTS reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    analysis_id UUID NOT NULL REFERENCES analyses(id) ON DELETE CASCADE,
    rapporteur_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    reason TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('FAUX_POSITIF', 'FAUX_NEGATIF', 'SOURCES_MANQUANTES', 'EXTRAIT_INCORRECT', 'AUTRE')),
    statut TEXT NOT NULL DEFAULT 'EN_ATTENTE' CHECK (statut IN ('EN_ATTENTE', 'EN_COURS', 'RESOLU', 'REJETE')),
    resolution TEXT,
    resolu_par UUID REFERENCES profiles(id) ON DELETE SET NULL,
    resolu_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_reports_analysis ON reports(analysis_id);
CREATE INDEX IF NOT EXISTS idx_reports_statut ON reports(statut);
CREATE INDEX IF NOT EXISTS idx_reports_rapporteur ON reports(rapporteur_id);

-- Annotations des vérificateurs (BF-021)
CREATE TABLE IF NOT EXISTS annotations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    report_id UUID NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    analysis_id UUID NOT NULL REFERENCES analyses(id) ON DELETE CASCADE,
    claim_id UUID REFERENCES claims(id) ON DELETE SET NULL,
    verificateur_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    content TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('CORRECTION', 'PRECISION', 'CONTESTATION')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_annotations_report ON annotations(report_id);
CREATE INDEX IF NOT EXISTS idx_annotations_analysis ON annotations(analysis_id);
CREATE INDEX IF NOT EXISTS idx_annotations_verificateur ON annotations(verificateur_id);

-- Extension de la table profiles pour M10 (si pas déjà fait)
-- quota_jour, statut, role déjà dans migration initiale

-- Vue pour le dashboard admin : analyses avec info de signalement
CREATE OR REPLACE VIEW admin_analyses_summary AS
SELECT
    a.id,
    a.user_id,
    u.email as user_email,
    a.statut,
    a.etape,
    a.score_confiance,
    a.creee_le,
    a.terminee_le,
    a.jetons_consommes,
    a.appels_externes,
    COALESCE(r.report_count, 0) as nb_signalements,
    COALESCE(r.latest_report_status, 'AUCUN') as dernier_signalement_statut
FROM analyses a
LEFT JOIN auth.users u ON a.user_id = u.id
LEFT JOIN (
    SELECT
        analysis_id,
        COUNT(*) as report_count,
        MAX(statut) as latest_report_status
    FROM reports
    GROUP BY analysis_id
) r ON a.id = r.analysis_id;

-- Vue pour les stats admin
CREATE OR REPLACE VIEW admin_stats AS
SELECT
    (SELECT COUNT(*) FROM profiles WHERE role = 'USER') as total_users,
    (SELECT COUNT(*) FROM analyses) as total_analyses,
    (SELECT COUNT(*) FROM analyses WHERE creee_le >= CURRENT_DATE) as analyses_today,
    (SELECT COUNT(*) FROM reports WHERE statut = 'EN_ATTENTE') as pending_reports,
    (SELECT COUNT(*) FROM analyses WHERE statut = 'ANCREE') as anchored_analyses,
    (SELECT COUNT(*) FROM analyses WHERE statut = 'ECHEC') as failed_analyses,
    (SELECT SUM(jetons_consommes) FROM analyses) as total_tokens,
    (SELECT SUM(appels_externes) FROM analyses) as total_external_calls;

-- RLS pour reports
ALTER TABLE reports ENABLE ROW LEVEL SECURITY;

-- L'utilisateur voit ses propres signalements
CREATE POLICY "Users can view own reports" ON reports
    FOR SELECT USING (rapporteur_id = auth.uid());

-- L'utilisateur peut créer un signalement
CREATE POLICY "Users can create reports" ON reports
    FOR INSERT WITH CHECK (rapporteur_id = auth.uid());

-- Admin/vérificateur voient tous les signalements
CREATE POLICY "Admins can view all reports" ON reports
    FOR SELECT USING (
        EXISTS (
            SELECT 1 FROM profiles
            WHERE id = auth.uid() AND role IN ('ADMIN', 'VERIFIER') AND statut = 'ACTIF'
        )
    );

-- Admin peut mettre à jour (résoudre)
CREATE POLICY "Admins can update reports" ON reports
    FOR UPDATE USING (
        EXISTS (
            SELECT 1 FROM profiles
            WHERE id = auth.uid() AND role = 'ADMIN' AND statut = 'ACTIF'
        )
    );

-- RLS pour annotations
ALTER TABLE annotations ENABLE ROW LEVEL SECURITY;

-- Vérificateur/admin voient toutes les annotations
CREATE POLICY "Verifiers can view annotations" ON annotations
    FOR SELECT USING (
        EXISTS (
            SELECT 1 FROM profiles
            WHERE id = auth.uid() AND role IN ('ADMIN', 'VERIFIER') AND statut = 'ACTIF'
        )
    );

-- Vérificateur/admin peuvent créer des annotations
CREATE POLICY "Verifiers can create annotations" ON annotations
    FOR INSERT WITH CHECK (
        EXISTS (
            SELECT 1 FROM profiles
            WHERE id = auth.uid() AND role IN ('ADMIN', 'VERIFIER') AND statut = 'ACTIF'
        )
    );

-- Fonction pour créer un compte admin (à exécuter une fois)
-- SELECT create_admin_user('admin@proofnews.example', 'motdepasse_securise');

-- Fonction helper pour promouvoir un utilisateur en admin
CREATE OR REPLACE FUNCTION promote_to_admin(user_email TEXT)
RETURNS VOID LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
    UPDATE profiles
    SET role = 'ADMIN', statut = 'ACTIF'
    WHERE id = (SELECT id FROM auth.users WHERE email = user_email);

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Utilisateur non trouvé: %', user_email;
    END IF;

    INSERT INTO audit_events (acteur_id, action, cible, details)
    VALUES (
        (SELECT id FROM auth.users WHERE email = user_email),
        'PROMOTE_TO_ADMIN',
        (SELECT id FROM profiles WHERE id = (SELECT id FROM auth.users WHERE email = user_email)),
        jsonb_build_object('email', user_email)
    );
END $$;

-- Fonction pour suspendre/réactiver un utilisateur
CREATE OR REPLACE FUNCTION set_user_status(user_email TEXT, new_status TEXT)
RETURNS VOID LANGUAGE plpgsql SECURITY DEFINER AS $$
BEGIN
    IF new_status NOT IN ('ACTIF', 'SUSPENDU') THEN
        RAISE EXCEPTION 'Statut invalide: %', new_status;
    END IF;

    UPDATE profiles
    SET statut = new_status
    WHERE id = (SELECT id FROM auth.users WHERE email = user_email);

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Utilisateur non trouvé: %', user_email;
    END IF;

    INSERT INTO audit_events (acteur_id, action, cible, details)
    VALUES (
        (SELECT id FROM auth.users WHERE email = user_email),
        'SET_USER_STATUS',
        (SELECT id FROM profiles WHERE id = (SELECT id FROM auth.users WHERE email = user_email)),
        jsonb_build_object('email', user_email, 'statut', new_status)
    );
END $$;

-- Seed initial pour les domaines de confiance (exemple)
INSERT INTO trusted_domains (domaine, niveau) VALUES
    ('gouvernement.fr', 'N1'),
    ('legifrance.gouv.fr', 'N1'),
    ('service-public.fr', 'N1'),
    ('europa.eu', 'N1'),
    ('who.int', 'N1'),
    ('lemonde.fr', 'N2'),
    ('lefigaro.fr', 'N2'),
    ('liberation.fr', 'N2'),
    ('franceinfo.fr', 'N2'),
    ('reuters.com', 'N1'),
    ('apnews.com', 'N1'),
    ('afp.com', 'N1'),
    ('snopes.com', 'N2'),
    ('factcheck.org', 'N2'),
    ('hoaxbuster.com', 'N3')
ON CONFLICT (domaine) DO NOTHING;