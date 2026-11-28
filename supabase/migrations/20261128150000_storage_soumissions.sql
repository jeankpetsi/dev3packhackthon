-- Fichiers image et vidéo. Le bucket reste privé : seul le serveur y écrit et y lit.

insert into storage.buckets (id, name, public)
values ('soumissions', 'soumissions', false)
on conflict (id) do nothing;
