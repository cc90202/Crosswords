# Parole Crociate Crittografate

Questo software prova a risolvere le parole crociate crittografate dove ad ogni numero corrisponde una lettera e un piccolo numero di lettere è noto.
Funziona con un vocabolario italiano.

## Funzionalità

- Lo schema può essere inserito dall'utente oppure caricato da file.
- Alcuni schemi sono già presenti nella cartella `schemi`.
- Fare riferimento a uno di quelli per poter creare il proprio schema.
- L'algoritmo di risoluzione è basato su un sistema di **map e reduce** + vincoli.

## Utilizzo

1. Avvia il programma.
2. Scegli se caricare uno schema da file o inserirlo manualmente.
3. Al termine dell'elaborazione viene chiesto se lo schema risolto è corretto.
4. Se non lo fosse, è probabile che manchi qualche parola nel vocabolario.


## Esempio di caricamento da file:
digitare al prompt: resources/schema.txt

## Esecuzione
cargo run --release
In debug sono attive le stampe a console per vedere il progresso dell'algoritmo.
