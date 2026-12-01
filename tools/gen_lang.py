#!/usr/bin/env python3
"""Writes lang/<code>/LC_MESSAGES/uvd.po from the table below.

Run from the project folder after changing interface texts in ui/app.slint:
    python tools/gen_lang.py
Every @tr("...") text in ui/app.slint must have a row here (the script checks).
Order of translations: Ukrainian, German, Italian, Spanish.
"""
import os, re, sys

LANGS = ["uk", "de", "it", "es"]
T = {
 "Video downloader": ["Завантажувач відео", "Video-Downloader", "Scarica video", "Descargador de vídeos"],
 "Downloads in progress: {}": ["Завантажується: {}", "Laufende Downloads: {}", "Download in corso: {}", "Descargas en curso: {}"],
 "Settings": ["Налаштування", "Einstellungen", "Impostazioni", "Ajustes"],
 "Paste a link from YouTube, TikTok, X, Instagram…": ["Вставте посилання з YouTube, TikTok, X, Instagram…", "Link von YouTube, TikTok, X, Instagram einfügen…", "Incolla un link da YouTube, TikTok, X, Instagram…", "Pega un enlace de YouTube, TikTok, X, Instagram…"],
 "Paste": ["Вставити", "Einfügen", "Incolla", "Pegar"],
 "Download": ["Завантажити", "Herunterladen", "Scarica", "Descargar"],
 "Video": ["Відео", "Video", "Video", "Vídeo"],
 "Audio": ["Аудіо", "Audio", "Audio", "Audio"],
 "Photos & GIFs": ["Фото і GIF", "Fotos & GIFs", "Foto e GIF", "Fotos y GIF"],
 "Best": ["Найкраща", "Beste", "Migliore", "Mejor"],
 "Saves all photos and GIFs of a post": ["Зберігає всі фото та GIF із допису", "Speichert alle Fotos und GIFs eines Beitrags", "Salva tutte le foto e le GIF di un post", "Guarda todas las fotos y GIF de una publicación"],
 "Subtitles": ["Субтитри", "Untertitel", "Sottotitoli", "Subtítulos"],
 "Embed cover image": ["Вбудувати обкладинку", "Titelbild einbetten", "Incorpora copertina", "Incrustar portada"],
 "Browser cookies (18+)": ["Cookies браузера (18+)", "Browser-Cookies (18+)", "Cookie del browser (18+)", "Cookies del navegador (18+)"],
 "Nothing here yet": ["Тут поки що порожньо", "Noch nichts hier", "Ancora niente qui", "Aún no hay nada"],
 "Paste a link above and press Download.": ["Вставте посилання вгорі та натисніть «Завантажити».", "Füge oben einen Link ein und klicke auf „Herunterladen“.", "Incolla un link qui sopra e premi «Scarica».", "Pega un enlace arriba y pulsa «Descargar»."],
 "Change folder": ["Змінити папку", "Ordner ändern", "Cambia cartella", "Cambiar carpeta"],
 "Open folder": ["Відкрити папку", "Ordner öffnen", "Apri cartella", "Abrir carpeta"],
 "Clear finished": ["Очистити завершені", "Fertige entfernen", "Rimuovi completati", "Quitar terminadas"],
 "Age-restricted videos": ["Відео з віковим обмеженням", "Videos mit Altersbeschränkung", "Video con limiti di età", "Vídeos con restricción de edad"],
 "Some videos only play when you're signed in. UVD can borrow the sign-in cookies from a browser where you're logged in (YouTube, X, TikTok, Instagram). Nothing is uploaded; the cookies go straight to the download tools on this computer.": [
   "Деякі відео доступні лише після входу в акаунт. UVD може взяти cookies входу з браузера, де ви увійшли (YouTube, X, TikTok, Instagram). Нічого нікуди не надсилається: cookies передаються лише інструментам завантаження на цьому комп'ютері.",
   "Manche Videos sind nur nach der Anmeldung verfügbar. UVD kann die Anmelde-Cookies eines Browsers verwenden, in dem du angemeldet bist (YouTube, X, TikTok, Instagram). Es wird nichts hochgeladen; die Cookies gehen direkt an die Download-Werkzeuge auf diesem Computer.",
   "Alcuni video sono disponibili solo dopo l'accesso. UVD può usare i cookie di accesso di un browser in cui hai effettuato il login (YouTube, X, TikTok, Instagram). Non viene caricato nulla: i cookie passano direttamente agli strumenti di download su questo computer.",
   "Algunos vídeos solo están disponibles tras iniciar sesión. UVD puede usar las cookies de sesión de un navegador en el que hayas iniciado sesión (YouTube, X, TikTok, Instagram). No se sube nada: las cookies van directamente a las herramientas de descarga de este equipo."],
 "Sign in with your browser": ["Вхід через ваш браузер", "Mit deinem Browser anmelden", "Accedi con il tuo browser", "Iniciar sesión con tu navegador"],
 "Cancel": ["Скасувати", "Abbrechen", "Annulla", "Cancelar"],
 "Sign out": ["Вийти", "Abmelden", "Esci", "Cerrar sesión"],
 "Opens your default browser in a separate window just for UVD. The sign-in is saved on this computer.": [
   "Відкриває ваш типовий браузер в окремому вікні лише для UVD. Вхід зберігається на цьому комп'ютері.",
   "Öffnet deinen Standardbrowser in einem eigenen Fenster nur für UVD. Die Anmeldung wird auf diesem Computer gespeichert.",
   "Apre il tuo browser predefinito in una finestra separata solo per UVD. L'accesso viene salvato su questo computer.",
   "Abre tu navegador predeterminado en una ventana aparte solo para UVD. El inicio de sesión se guarda en este equipo."],
 "Use browser cookies": ["Використовувати cookies браузера", "Browser-Cookies verwenden", "Usa i cookie del browser", "Usar cookies del navegador"],
 "Firefox is the most reliable. Chrome and Edge lock their cookies while running, so close them first or use a cookies.txt file instead.": [
   "Firefox працює найнадійніше. Chrome та Edge блокують свої cookies, поки запущені, тож спершу закрийте їх або скористайтеся файлом cookies.txt.",
   "Firefox funktioniert am zuverlässigsten. Chrome und Edge sperren ihre Cookies, solange sie laufen – schließe sie vorher oder verwende eine cookies.txt-Datei.",
   "Firefox è il più affidabile. Chrome ed Edge bloccano i propri cookie mentre sono aperti: chiudili prima oppure usa un file cookies.txt.",
   "Firefox es el más fiable. Chrome y Edge bloquean sus cookies mientras están abiertos: ciérralos antes o usa un archivo cookies.txt."],
 "No cookies.txt file selected": ["Файл cookies.txt не вибрано", "Keine cookies.txt-Datei ausgewählt", "Nessun file cookies.txt selezionato", "Ningún archivo cookies.txt seleccionado"],
 "Remove": ["Прибрати", "Entfernen", "Rimuovi", "Quitar"],
 "Choose file": ["Вибрати файл", "Datei wählen", "Scegli file", "Elegir archivo"],
 "Subtitle languages": ["Мови субтитрів", "Untertitelsprachen", "Lingue dei sottotitoli", "Idiomas de los subtítulos"],
 "Language codes separated by commas, used when Subtitles is on.": ["Коди мов через кому; діє, коли ввімкнено «Субтитри».", "Sprachcodes, durch Kommas getrennt; gilt, wenn „Untertitel“ aktiviert ist.", "Codici lingua separati da virgole; valgono quando «Sottotitoli» è attivo.", "Códigos de idioma separados por comas; se usan cuando «Subtítulos» está activado."],
 "Downloads at the same time": ["Одночасних завантажень", "Gleichzeitige Downloads", "Download simultanei", "Descargas simultáneas"],
 "Font": ["Шрифт", "Schriftart", "Carattere", "Fuente"],
 "Language": ["Мова", "Sprache", "Lingua", "Idioma"],
 "yt-dlp version unknown": ["Версія yt-dlp невідома", "yt-dlp-Version unbekannt", "Versione di yt-dlp sconosciuta", "Versión de yt-dlp desconocida"],
 "yt-dlp version {}": ["Версія yt-dlp: {}", "yt-dlp-Version {}", "Versione di yt-dlp: {}", "Versión de yt-dlp: {}"],
 "Updating…": ["Оновлення…", "Aktualisiere…", "Aggiornamento…", "Actualizando…"],
 "Check for update": ["Перевірити оновлення", "Nach Update suchen", "Cerca aggiornamenti", "Buscar actualización"],
 "If downloads suddenly stop working, updating yt-dlp usually fixes it.": ["Якщо завантаження раптом перестали працювати, зазвичай допомагає оновлення yt-dlp.", "Wenn Downloads plötzlich nicht mehr funktionieren, hilft meist ein Update von yt-dlp.", "Se i download smettono di funzionare all'improvviso, di solito basta aggiornare yt-dlp.", "Si las descargas dejan de funcionar de repente, actualizar yt-dlp suele solucionarlo."],
 "Version {}": ["Версія {}", "Version {}", "Versione {}", "Versión {}"],
 "Developed by Y. Pylypchuk": ["Розробник: Y. Pylypchuk", "Entwickelt von Y. Pylypchuk", "Sviluppato da Y. Pylypchuk", "Desarrollado por Y. Pylypchuk"],
 "Setting up UVD": ["Налаштування UVD", "UVD wird eingerichtet", "Configurazione di UVD", "Configurando UVD"],
 "Setup didn't finish": ["Налаштування не завершилося", "Einrichtung nicht abgeschlossen", "Configurazione non completata", "La configuración no terminó"],
 "Downloading the tools UVD needs (yt-dlp, FFmpeg, Deno, gallery-dl) from their official release pages. This happens once and takes a minute or two.": [
   "Завантажуються потрібні UVD інструменти (yt-dlp, FFmpeg, Deno, gallery-dl) з їхніх офіційних сторінок. Це відбувається один раз і триває хвилину-дві.",
   "Die von UVD benötigten Werkzeuge (yt-dlp, FFmpeg, Deno, gallery-dl) werden von ihren offiziellen Release-Seiten geladen. Das passiert nur einmal und dauert ein bis zwei Minuten.",
   "Scaricamento degli strumenti necessari a UVD (yt-dlp, FFmpeg, Deno, gallery-dl) dalle pagine ufficiali. Succede una sola volta e richiede uno o due minuti.",
   "Descargando las herramientas que UVD necesita (yt-dlp, FFmpeg, Deno, gallery-dl) desde sus páginas oficiales. Solo ocurre una vez y tarda uno o dos minutos."],
 "Choose videos to download": ["Виберіть відео для завантаження", "Videos zum Herunterladen auswählen", "Scegli i video da scaricare", "Elige los vídeos que quieres descargar"],
 "Select all": ["Вибрати всі", "Alle auswählen", "Seleziona tutti", "Seleccionar todos"],
 "Clear selection": ["Зняти вибір", "Auswahl aufheben", "Deseleziona tutti", "Quitar selección"],
 "Selected: {} of {}": ["Вибрано: {} з {}", "Ausgewählt: {} von {}", "Selezionati: {} di {}", "Seleccionados: {} de {}"],
 "Download selected ({})": ["Завантажити вибрані ({})", "Auswahl herunterladen ({})", "Scarica selezionati ({})", "Descargar seleccionados ({})"],
 "Try again": ["Спробувати ще раз", "Erneut versuchen", "Riprova", "Reintentar"],
}

def esc(s):
    return s.replace("\\", "\\\\").replace('"', '\\"')

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    src = open(os.path.join(root, "ui", "app.slint"), encoding="utf-8").read()
    # Each text with the component it sits in (Slint uses the component name as context).
    comps = [(m.start(), m.group(1)) for m in re.finditer(r"^(?:export )?component (\w+)", src, re.M)]
    used = []
    for m in re.finditer(r'@tr\("((?:[^"\\]|\\.)*)"', src):
        ctx = [name for pos, name in comps if pos < m.start()][-1]
        if (ctx, m.group(1)) not in used:
            used.append((ctx, m.group(1)))
    missing = sorted({t for _, t in used} - set(T))
    unused = sorted(set(T) - {t for _, t in used})
    if missing or unused:
        sys.exit(f"Missing translations: {missing}\nNot used in app.slint: {unused}")
    for i, lang in enumerate(LANGS):
        for en, tr in T.items():
            assert en.count("{}") == tr[i].count("{}"), (lang, en)
        d = os.path.join(root, "lang", lang, "LC_MESSAGES")
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "uvd.po"), "w", encoding="utf-8", newline="\n") as f:
            f.write(f'msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Language: {lang}\\n"\n')
            for ctx, en in used:
                f.write(f'\nmsgctxt "{ctx}"\nmsgid "{esc(en)}"\nmsgstr "{esc(T[en][i])}"\n')
    print(f"Wrote {len(used)} texts for {', '.join(LANGS)}")

if __name__ == "__main__":
    main()
