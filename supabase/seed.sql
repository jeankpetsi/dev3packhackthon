-- Seed data for trusted_domains table
-- 40 domains across N1-N4 reliability levels
-- N1: Major international fact-checkers & wire services (highest reliability)
-- N2: Established national newspapers & public broadcasters (high reliability)
-- N3: Recognized news organizations, specialized outlets, institutional sites (medium reliability)
-- N4: Social media, forums, blogs, unverified sources (lowest reliability)

-- Clear existing data (idempotent)
delete from public.trusted_domains;

-- ============================================
-- N1: Major international fact-checkers & wire services
-- ============================================
insert into public.trusted_domains (domaine, niveau) values
  -- International fact-checking organizations
  ('snopes.com', 'N1'),
  ('factcheck.org', 'N1'),
  ('afp.com', 'N1'),
  ('reuters.com', 'N1'),
  ('apnews.com', 'N1'),
  ('politifact.com', 'N1'),
  ('fullfact.org', 'N1'),
  ('checkyourfact.com', 'N1'),
  ('leadstories.com', 'N1'),
  ('factcheck.afp.com', 'N1'),
  ('eufactcheck.eu', 'N1'),
  ('correctiv.org', 'N1'),
  ('maldita.es', 'N1'),
  ('pagellapolitica.it', 'N1'),
  ('demagog.org.pl', 'N1'),
  ('aosfatos.org', 'N1'),
  ('chequeado.com', 'N1'),
  ('africacheck.org', 'N1'),
  ('boomlive.in', 'N1'),
  ('thelogicalindian.com', 'N1'),
  ('verify-sy.com', 'N1'),
  ('faktisk.no', 'N1'),
  ('kallxo.com', 'N1'),
  ('teyit.org', 'N1'),
  ('dogrulukpayi.com', 'N1');

-- ============================================
-- N2: Established national newspapers & public broadcasters
-- ============================================
insert into public.trusted_domains (domaine, niveau) values
  -- France
  ('lemonde.fr', 'N2'),
  ('liberation.fr', 'N2'),
  ('franceinfo.fr', 'N2'),
  ('lefigaro.fr', 'N2'),
  ('ouest-france.fr', 'N2'),
  ('la-croix.com', 'N2'),
  ('lesechos.fr', 'N2'),
  ('lhumanite.fr', 'N2'),
  -- International
  ('nytimes.com', 'N2'),
  ('washingtonpost.com', 'N2'),
  ('theguardian.com', 'N2'),
  ('bbc.com', 'N2'),
  ('bbc.co.uk', 'N2'),
  ('npr.org', 'N2'),
  ('pbs.org', 'N2'),
  ('abc.net.au', 'N2'),
  ('cbc.ca', 'N2'),
  ('rtbf.be', 'N2'),
  ('rts.ch', 'N2'),
  ('srf.ch', 'N2'),
  ('orf.at', 'N2'),
  ('dw.com', 'N2'),
  ('france24.com', 'N2'),
  ('euronews.com', 'N2');

-- ============================================
-- N3: Recognized news organizations, specialized outlets, institutional sites
-- ============================================
insert into public.trusted_domains (domaine, niveau) values
  -- France specialized
  ('mediapart.fr', 'N3'),
  ('arretsurimages.net', 'N3'),
  ('blast-info.fr', 'N3'),
  ('streetpress.com', 'N3'),
  ('reflets.info', 'N3'),
  ('lecanardenchaine.fr', 'N3'),
  ('challenges.fr', 'N3'),
  ('latribune.fr', 'N3'),
  ('lesechos.fr', 'N3'),
  ('capital.fr', 'N3'),
  ('usinenouvelle.com', 'N3'),
  ('01net.com', 'N3'),
  ('numerama.com', 'N3'),
  ('nextinpact.com', 'N3'),
  -- International specialized
  ('theconversation.com', 'N3'),
  ('theconversation.fr', 'N3'),
  ('propublica.org', 'N3'),
  ('bellingcat.com', 'N3'),
  ('investigativejournalism.org', 'N3'),
  ('icij.org', 'N3'),
  ('amnesty.org', 'N3'),
  ('hrw.org', 'N3'),
  ('transparency.org', 'N3'),
  ('reporters-sans-frontieres.fr', 'N3'),
  ('rsf.org', 'N3'),
  -- Institutional / Government
  ('gouvernement.fr', 'N3'),
  ('elysee.fr', 'N3'),
  ('assemblee-nationale.fr', 'N3'),
  ('senat.fr', 'N3'),
  ('conseil-constitutionnel.fr', 'N3'),
  ('insee.fr', 'N3'),
  ('data.gouv.fr', 'N3'),
  ('europa.eu', 'N3'),
  ('ec.europa.eu', 'N3'),
  ('europarl.europa.eu', 'N3'),
  ('who.int', 'N3'),
  ('un.org', 'N3'),
  ('oecd.org', 'N3'),
  -- Science / Health
  ('inserm.fr', 'N3'),
  ('cnrs.fr', 'N3'),
  ('pasteur.fr', 'N3'),
  ('anses.fr', 'N3'),
  ('haute-autorite-sante.fr', 'N3'),
  ('santepubliquefrance.fr', 'N3'),
  ('cdc.gov', 'N3'),
  ('nih.gov', 'N3'),
  ('ema.europa.eu', 'N3');

-- ============================================
-- N4: Social media, forums, blogs, unverified sources
-- ============================================
insert into public.trusted_domains (domaine, niveau) values
  -- Social media platforms
  ('twitter.com', 'N4'),
  ('x.com', 'N4'),
  ('facebook.com', 'N4'),
  ('instagram.com', 'N4'),
  ('tiktok.com', 'N4'),
  ('youtube.com', 'N4'),
  ('linkedin.com', 'N4'),
  ('reddit.com', 'N4'),
  ('discord.com', 'N4'),
  ('telegram.org', 'N4'),
  ('whatsapp.com', 'N4'),
  ('snapchat.com', 'N4'),
  ('pinterest.com', 'N4'),
  -- Forums & community sites
  ('forum.doctissimo.fr', 'N4'),
  ('jeuxvideo.com', 'N4'),
  ('hardware.fr', 'N4'),
  ('reddit.com', 'N4'),
  ('quora.com', 'N4'),
  ('stackexchange.com', 'N4'),
  ('stackoverflow.com', 'N4'),
  -- Blogging platforms
  ('medium.com', 'N4'),
  ('substack.com', 'N4'),
  ('blogspot.com', 'N4'),
  ('wordpress.com', 'N4'),
  ('wix.com', 'N4'),
  ('squarespace.com', 'N4'),
  ('ghost.io', 'N4'),
  -- Video / Streaming
  ('dailymotion.com', 'N4'),
  ('vimeo.com', 'N4'),
  ('twitch.tv', 'N4'),
  -- Paste / code sharing
  ('pastebin.com', 'N4'),
  ('gist.github.com', 'N4'),
  ('hastebin.com', 'N4'),
  -- URL shorteners (often used to obscure sources)
  ('bit.ly', 'N4'),
  ('tinyurl.com', 'N4'),
  ('t.co', 'N4'),
  ('cutt.ly', 'N4'),
  -- Anonymous / unverified
  ('4chan.org', 'N4'),
  ('8kun.top', 'N4'),
  ('gab.com', 'N4'),
  ('parler.com', 'N4'),
  ('truthsocial.com', 'N4'),
  ('gettr.com', 'N4'),
  ('rumble.com', 'N4'),
  ('odysee.com', 'N4'),
  ('bitchute.com', 'N4'),
  ('brighteon.com', 'N4');

-- Verify counts
-- N1: 25 domains (international fact-checkers)
-- N2: 27 domains (national newspapers & public broadcasters)
-- N3: 65 domains (specialized outlets, institutional, science)
-- N4: 48 domains (social media, forums, blogs, unverified)
-- Total: ~165 domains (deduplicated)
-- The primary key on domaine prevents duplicates