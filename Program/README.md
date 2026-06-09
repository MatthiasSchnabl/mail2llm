# mail2llm Program-Ordner (Windows)

Dieser Ordner ist deine **lokale Laufumgebung** für mail2llm unter Windows.

| Pfad | Zweck |
|------|--------|
| `mail2llm.exe` | CLI-Binary (nach `scripts\setup-program.ps1`) |
| `local_samples\` | **Input** — hier `.eml` und `.msg` ablegen |
| `local_out\` | **Output** — konvertierte `.md` / `.html` / Assets |

## Einrichtung (einmalig)

Im Repository-Root (PowerShell):

```powershell
.\scripts\setup-program.ps1
```

Danach in **neuer** cmd oder PowerShell:

```text
mail2llm
```

## Batch-Konvertierung

```cmd
mail2llm --batch --input C:\Users\Schnabl\Documents\Entwicklung\mail2llm\Program\local_samples --output C:\Users\Schnabl\Documents\Entwicklung\mail2llm\Program\local_out --format md --recursive --overwrite replace
```

Im interaktiven Modus werden `local_samples` und `local_out` unter diesem Ordner automatisch vorgeschlagen (`MAIL2LLM_HOME`).

Dieser Ordner enthält lokale Daten — `mail2llm.exe`, `local_samples/` und `local_out/` werden nicht ins Git committed.
