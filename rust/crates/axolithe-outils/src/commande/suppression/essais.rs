use std::fs;

use super::peut_effacer;

fn verifier(powershell: bool, attendu: bool, lignes: &[&str]) {
    for ligne in lignes {
        assert_eq!(peut_effacer(ligne, powershell, None), attendu, "{ligne}");
    }
}

/// Un nom seul désigne des fichiers quand il est là et n'est pas une branche : git, lui, ne demande rien avant de les remplacer.
#[test]
fn git_checkout_d_un_nom_qui_est_la_previent_une_branche_non() {
    let depot = tempfile::tempdir().unwrap();
    let racine = depot.path();
    for dossier in [".git/refs/heads", "src", "docs", "web", "v1"] {
        fs::create_dir_all(racine.join(dossier)).unwrap();
    }
    for fichier in ["a.txt", "src/b.txt", ".git/refs/heads/docs"] {
        fs::write(racine.join(fichier), "x").unwrap();
    }
    let empaquetees = "# pack-refs with: peeled\n1111 refs/heads/web\n2222 refs/tags/v1\n";
    fs::write(racine.join(".git/packed-refs"), empaquetees).unwrap();
    for (attendu, lignes) in [
        (
            true,
            &[
                "git checkout a.txt",
                "git checkout ./a.txt",
                "git checkout src/",
                "git checkout docs/",
                "git checkout -q a.txt",
                "git checkout \"*.txt\"",
                "git checkout :/",
                "git checkout .",
                "cd src && git checkout b.txt",
                "git -C src checkout b.txt",
                "bash -c 'git checkout a.txt'",
            ][..],
        ),
        (
            false,
            &[
                "git checkout main",
                "git checkout -q main",
                "git checkout docs",
                "git checkout web",
                "git checkout v1",
                "git checkout -b src",
                "git checkout b.txt",
                "git switch autre",
            ][..],
        ),
    ] {
        for ligne in lignes {
            assert_eq!(peut_effacer(ligne, false, Some(racine)), attendu, "{ligne}");
        }
    }
}

#[test]
fn ce_qui_efface_se_voit_ou_qu_il_soit_dans_la_ligne() {
    verifier(
        false,
        true,
        &[
            "rm notes.txt",
            "rm -rf build && npm run build",
            "cd build; rmdir vide",
            "ls | xargs -n 1 rm",
            "find . -name '*.tmp' | xargs -I {} rm {}",
            "find . -name '*.tmp' -delete",
            "find . -name '*.tmp' -exec rm {} \\;",
            "for f in *.log; do rm \"$f\"; done",
            "if [ -f a ]; then rm a; fi",
            "sudo -u moi rm a",
            "TMP=/x rm -r a",
            "/usr/bin/rm a",
            "\\rm a",
            "(cd a && rm b)",
            "echo $(rm a)",
            "echo `rm a`",
            "{ rm a; }",
            "make 2>&1 && rm a",
            "bash -lc 'cd a && rm b'",
            "cmd //c del a.txt",
            "powershell -NoProfile -Command \"Remove-Item a\"",
            "git clean -fd",
            "git -C depot clean -fdx",
            "git rm vieux.txt",
            "git reset --hard",
            "git reset --hard HEAD~1 && npm test",
            "git checkout -- .",
            "git checkout .",
            "git checkout HEAD~2 src/a.rs",
            "git checkout main -- src/a.rs",
            "git checkout -f main",
            "git restore src/a.rs",
            "git restore --staged --worktree a",
            "git switch --discard-changes main",
            "git stash drop",
            "git stash clear",
            "git worktree remove ../essai",
            "git mv -f a b",
            "npx rimraf dist",
            "rsync -a --delete a/ b/",
            "cat <<FIN > a\nun texte\nFIN\nrm b",
            "rm \\\n  a",
        ],
    );
    verifier(
        true,
        true,
        &[
            "Remove-Item a.txt",
            "remove-item -Recurse -Force .\\build",
            "del a.txt",
            "erase a.txt",
            "rd vide",
            "ri a",
            "rm a",
            "rmdir a",
            "Get-ChildItem *.tmp | Remove-Item",
            "Get-ChildItem *.tmp | ForEach-Object { Remove-Item $_ }",
            "gci | %{ ri $_ }",
            "if (Test-Path a) { Remove-Item a }",
            "Write-Output \"C:\\dossier\\\"; rm a",
            "cmd /c \"rd /s /q build\"",
            "robocopy a b /MIR",
            "git clean -fd",
            "$t = @'\nun texte\n'@\nRemove-Item a",
        ],
    );
}

#[test]
fn dans_le_doute_ou_sans_rien_effacer_rien_n_est_dit() {
    verifier(
        false,
        false,
        &[
            "",
            "ls -la",
            "echo rm a",
            "echo 'rm -rf /'",
            "echo \"on fait ; rm a\"",
            "grep -rn rm src",
            "git commit -m \"rm: retire a\"",
            "git clean -n",
            "git clean -fdn",
            "git rm --cached a",
            "git reset HEAD a",
            "git reset --soft HEAD~1",
            "git checkout main",
            "git checkout -b neuve main",
            "git checkout -B neuve main",
            "git restore --staged a",
            "git switch main",
            "git stash",
            "git stash pop",
            "git worktree add ../essai",
            "git branch -D vieille",
            "git add -f a",
            "git push --force",
            "git status",
            "docker run --rm image",
            "npm run rm",
            "mkdir rm",
            "cat rm",
            "# rm a",
            "ls # puis rm a",
            "python nettoyer.py",
            "cat <<'FIN' > notes.md\nrm -rf build\nFIN",
            "cat <<-FIN > notes.md\nrm a\n\tFIN",
            "cat > rm",
            "x=(rm b)",
            "echo $(date) rm a",
            "echo \"pas fermé ; rm a",
            "del a.txt",
        ],
    );
    verifier(
        true,
        false,
        &[
            "Get-ChildItem",
            "Remove-Item a -WhatIf",
            "Remove-Item Env:\\ESSAI",
            "Remove-Variable x",
            "Write-Output 'rm a'",
            "\"rm\"",
            "@'\nrm a\n'@ | Set-Content a.sh",
            "Get-Content rm",
            "$x = 'del a'",
            "npm run del",
        ],
    );
}
