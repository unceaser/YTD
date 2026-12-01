#!/usr/bin/env python3
"""Writes app/src/main/res/values*/strings.xml from the table below.

Run from the android project folder after changing a text:
    python tools/gen_strings.py
Order of translations: English, Ukrainian, German, Italian, Spanish.
Placeholders use the Android form: %1$s (text), %1$d (number).
"""
import os

LANGS = ["", "uk", "de", "it", "es"]  # "" = English (res/values)

T = {
    # --- main screen
    "tagline": ["Video, photo and GIF downloader", "Завантажувач відео, фото та GIF", "Downloader für Videos, Fotos und GIFs", "Scarica video, foto e GIF", "Descargador de vídeos, fotos y GIF"],
    "downloads_in_progress": ["Downloads in progress: %1$d", "Завантажується: %1$d", "Laufende Downloads: %1$d", "Download in corso: %1$d", "Descargas en curso: %1$d"],
    "settings": ["Settings", "Налаштування", "Einstellungen", "Impostazioni", "Ajustes"],
    "paste_hint": ["Paste a link from YouTube, TikTok, X, Instagram…", "Вставте посилання з YouTube, TikTok, X, Instagram…", "Link von YouTube, TikTok, X, Instagram einfügen…", "Incolla un link da YouTube, TikTok, X, Instagram…", "Pega un enlace de YouTube, TikTok, X, Instagram…"],
    "paste": ["Paste", "Вставити", "Einfügen", "Incolla", "Pegar"],
    "download": ["Download", "Завантажити", "Herunterladen", "Scarica", "Descargar"],
    "video": ["Video", "Відео", "Video", "Video", "Vídeo"],
    "audio": ["Audio", "Аудіо", "Audio", "Audio", "Audio"],
    "best": ["Best", "Найкраща", "Beste", "Migliore", "Mejor"],
    "subtitles": ["Subtitles", "Субтитри", "Untertitel", "Sottotitoli", "Subtítulos"],
    "embed_cover": ["Embed cover image", "Вбудувати обкладинку", "Titelbild einbetten", "Incorpora copertina", "Incrustar portada"],
    "use_sign_in": ["Use my sign-in (18+)", "Використовувати мій вхід (18+)", "Meine Anmeldung verwenden (18+)", "Usa il mio accesso (18+)", "Usar mi inicio de sesión (18+)"],
    "clear_finished": ["Clear finished", "Очистити завершені", "Fertige entfernen", "Rimuovi completati", "Quitar terminadas"],
    "open": ["Open", "Відкрити", "Öffnen", "Apri", "Abrir"],
    "retry": ["Retry", "Повторити", "Wiederholen", "Riprova", "Reintentar"],
    "remove": ["Remove", "Прибрати", "Entfernen", "Rimuovi", "Quitar"],
    "cancel": ["Cancel", "Скасувати", "Abbrechen", "Annulla", "Cancelar"],
    "back": ["Back", "Назад", "Zurück", "Indietro", "Atrás"],
    # --- settings
    "language": ["Language", "Мова", "Sprache", "Lingua", "Idioma"],
    "font": ["Font", "Шрифт", "Schriftart", "Carattere", "Fuente"],
    "concurrent": ["Downloads at the same time", "Одночасних завантажень", "Gleichzeitige Downloads", "Download simultanei", "Descargas simultáneas"],
    "subtitle_langs": ["Subtitle languages", "Мови субтитрів", "Untertitelsprachen", "Lingue dei sottotitoli", "Idiomas de los subtítulos"],
    "subtitle_langs_hint": ["Language codes separated by commas, used when Subtitles is on.", "Коди мов через кому; діє, коли ввімкнено «Субтитри».", "Sprachcodes, durch Kommas getrennt; gilt, wenn „Untertitel“ aktiviert ist.", "Codici lingua separati da virgole; valgono quando «Sottotitoli» è attivo.", "Códigos de idioma separados por comas; se usan cuando «Subtítulos» está activado."],
    "ytdlp_version_unknown": ["yt-dlp version unknown", "Версія yt-dlp невідома", "yt-dlp-Version unbekannt", "Versione di yt-dlp sconosciuta", "Versión de yt-dlp desconocida"],
    "ytdlp_version": ["yt-dlp version %1$s", "Версія yt-dlp: %1$s", "yt-dlp-Version %1$s", "Versione di yt-dlp: %1$s", "Versión de yt-dlp: %1$s"],
    "updating": ["Updating…", "Оновлення…", "Aktualisiere…", "Aggiornamento…", "Actualizando…"],
    "check_update": ["Check for update", "Перевірити оновлення", "Nach Update suchen", "Cerca aggiornamenti", "Buscar actualización"],
    "update_hint": ["If downloads suddenly stop working, updating yt-dlp usually fixes it.", "Якщо завантаження раптом перестали працювати, зазвичай допомагає оновлення yt-dlp.", "Wenn Downloads plötzlich nicht mehr funktionieren, hilft meist ein Update von yt-dlp.", "Se i download smettono di funzionare all'improvviso, di solito basta aggiornare yt-dlp.", "Si las descargas dejan de funcionar de repente, actualizar yt-dlp suele solucionarlo."],
    "up_to_date": ["Up to date", "Актуальна версія", "Aktuell", "Aggiornato", "Actualizado"],
    "updated": ["Updated", "Оновлено", "Aktualisiert", "Aggiornato", "Actualizado"],
    "update_failed": ["Update failed. Check your internet connection.", "Не вдалося оновити. Перевірте з'єднання з інтернетом.", "Update fehlgeschlagen. Prüfe deine Internetverbindung.", "Aggiornamento non riuscito. Controlla la connessione a Internet.", "Error al actualizar. Comprueba tu conexión a Internet."],
    "version": ["Version %1$s", "Версія %1$s", "Version %1$s", "Versione %1$s", "Versión %1$s"],
    "developed_by": ["Developed by Y. Pylypchuk", "Розробник: Y. Pylypchuk", "Entwickelt von Y. Pylypchuk", "Sviluppato da Y. Pylypchuk", "Desarrollado por Y. Pylypchuk"],
    # --- sign-in
    "account": ["Account", "Акаунт", "Konto", "Account", "Cuenta"],
    "sign_in_title": ["Sign in to your account", "Вхід у свій акаунт", "Bei deinem Konto anmelden", "Accedi al tuo account", "Inicia sesión en tu cuenta"],
    "sign_in_hint": ["Needed for age-restricted videos and posts that are only shown to signed-in users. A sign-in page opens inside UVD; the sign-in is saved on this device only.", "Потрібно для відео з віковим обмеженням і дописів, які показують лише після входу. Сторінка входу відкривається всередині UVD; вхід зберігається лише на цьому пристрої.", "Nötig für Videos mit Altersbeschränkung und Beiträge, die nur angemeldeten Nutzern gezeigt werden. Die Anmeldeseite öffnet sich in UVD; die Anmeldung wird nur auf diesem Gerät gespeichert.", "Serve per i video con limiti di età e per i post visibili solo dopo l'accesso. La pagina di accesso si apre dentro UVD; l'accesso viene salvato solo su questo dispositivo.", "Necesario para vídeos con restricción de edad y publicaciones que solo se muestran tras iniciar sesión. La página de inicio de sesión se abre dentro de UVD; la sesión se guarda solo en este dispositivo."],
    "sign_out": ["Sign out", "Вийти", "Abmelden", "Esci", "Cerrar sesión"],
    "signed_in": ["Signed in. Failed downloads can now be retried.", "Вхід виконано. Невдалі завантаження тепер можна повторити.", "Angemeldet. Fehlgeschlagene Downloads können jetzt wiederholt werden.", "Accesso effettuato. Ora puoi riprovare i download non riusciti.", "Sesión iniciada. Ya puedes reintentar las descargas fallidas."],
    "signed_out": ["Signed out. The saved sign-in was deleted.", "Ви вийшли. Збережений вхід видалено.", "Abgemeldet. Die gespeicherte Anmeldung wurde gelöscht.", "Disconnesso. L'accesso salvato è stato eliminato.", "Sesión cerrada. Se eliminó el inicio de sesión guardado."],
    "sign_in_cancelled": ["Sign-in was not finished.", "Вхід не завершено.", "Die Anmeldung wurde nicht abgeschlossen.", "L'accesso non è stato completato.", "El inicio de sesión no se completó."],
    "sign_in_page": ["Sign in, and this page will close by itself", "Увійдіть — і ця сторінка закриється сама", "Melde dich an – diese Seite schließt sich von selbst", "Accedi: questa pagina si chiuderà da sola", "Inicia sesión y esta página se cerrará sola"],
    # --- statuses
    "preparing": ["Getting things ready…", "Підготовка…", "Vorbereitung…", "Preparazione…", "Preparando…"],
    "engine_failed": ["The download engine didn't start: %1$s", "Не вдалося запустити рушій завантаження: %1$s", "Die Download-Engine konnte nicht gestartet werden: %1$s", "Il motore di download non si è avviato: %1$s", "El motor de descarga no se inició: %1$s"],
    "getting_details": ["Getting video details…", "Отримання відомостей про відео…", "Videodetails werden abgerufen…", "Recupero dei dettagli del video…", "Obteniendo los datos del vídeo…"],
    "waiting": ["Waiting…", "Очікування…", "Wartet…", "In attesa…", "En espera…"],
    "starting": ["Starting…", "Запуск…", "Startet…", "Avvio…", "Iniciando…"],
    "finishing": ["Finishing up (merging and converting)…", "Завершення (об'єднання та конвертація)…", "Wird fertiggestellt (Zusammenfügen und Konvertieren)…", "Completamento (unione e conversione)…", "Finalizando (uniendo y convirtiendo)…"],
    "x_of_y": ["%1$s of %2$s", "%1$s з %2$s", "%1$s von %2$s", "%1$s di %2$s", "%1$s de %2$s"],
    "time_left": ["%1$s left", "залишилось %1$s", "noch %1$s", "%1$s rimanenti", "quedan %1$s"],
    "cancelled": ["Cancelled", "Скасовано", "Abgebrochen", "Annullato", "Cancelado"],
    "saved": ["Saved", "Збережено", "Gespeichert", "Salvato", "Guardado"],
    "notif_channel": ["Downloads", "Завантаження", "Downloads", "Download", "Descargas"],
    "notif_title": ["Downloading…", "Завантаження…", "Wird heruntergeladen…", "Download in corso…", "Descargando…"],
    # --- errors
    "err_playlist_empty": ["This playlist has no downloadable videos.", "У цьому плейлисті немає відео для завантаження.", "Diese Playlist enthält keine herunterladbaren Videos.", "Questa playlist non contiene video scaricabili.", "Esta lista no contiene vídeos descargables."],
    "err_age_signed_out": ["Age-restricted video. Sign in to your account in Settings, then retry.", "Відео з віковим обмеженням. Увійдіть в акаунт у налаштуваннях і повторіть.", "Video mit Altersbeschränkung. Melde dich in den Einstellungen bei deinem Konto an und versuche es erneut.", "Video con limiti di età. Accedi al tuo account nelle Impostazioni e riprova.", "Vídeo con restricción de edad. Inicia sesión en tu cuenta en Ajustes y reinténtalo."],
    "err_age_signed_in": ["Age-restricted video, and your sign-in didn't unlock it. Check that the account's age is confirmed, or sign in again.", "Відео з віковим обмеженням, і ваш вхід його не відкрив. Перевірте, що вік в акаунті підтверджено, або увійдіть ще раз.", "Video mit Altersbeschränkung, und deine Anmeldung hat es nicht freigeschaltet. Prüfe, ob das Alter des Kontos bestätigt ist, oder melde dich erneut an.", "Video con limiti di età, e il tuo accesso non l'ha sbloccato. Verifica che l'età dell'account sia confermata oppure accedi di nuovo.", "Vídeo con restricción de edad, y tu sesión no lo desbloqueó. Comprueba que la edad de la cuenta esté confirmada o inicia sesión de nuevo."],
    "err_blocked": ["The site is blocking this connection. Try again later, or sign in to your account in Settings.", "Сайт блокує це з'єднання. Спробуйте пізніше або увійдіть в акаунт у налаштуваннях.", "Die Seite blockiert diese Verbindung. Versuche es später noch einmal oder melde dich in den Einstellungen an.", "Il sito sta bloccando questa connessione. Riprova più tardi oppure accedi al tuo account nelle Impostazioni.", "El sitio está bloqueando esta conexión. Inténtalo más tarde o inicia sesión en tu cuenta en Ajustes."],
    "err_login_signed_out": ["This one needs a signed-in account. Sign in in Settings, then retry.", "Тут потрібен вхід в акаунт. Увійдіть у налаштуваннях і повторіть.", "Hierfür ist ein angemeldetes Konto nötig. Melde dich in den Einstellungen an und versuche es erneut.", "Qui serve un account con accesso effettuato. Accedi nelle Impostazioni e riprova.", "Esto requiere una cuenta con sesión iniciada. Inicia sesión en Ajustes y reinténtalo."],
    "err_login_signed_in": ["This one needs a signed-in account, and your saved sign-in didn't help. Sign in again in Settings.", "Тут потрібен вхід в акаунт, і збережений вхід не допоміг. Увійдіть ще раз у налаштуваннях.", "Hierfür ist ein angemeldetes Konto nötig, und die gespeicherte Anmeldung hat nicht geholfen. Melde dich in den Einstellungen erneut an.", "Qui serve un account con accesso effettuato, e l'accesso salvato non è bastato. Accedi di nuovo nelle Impostazioni.", "Esto requiere una cuenta con sesión iniciada, y la sesión guardada no sirvió. Inicia sesión de nuevo en Ajustes."],
    "err_no_video": ["This post has no video.", "У цьому дописі немає відео.", "Dieser Beitrag enthält kein Video.", "Questo post non contiene video.", "Esta publicación no tiene vídeo."],
    "err_private": ["This video is private.", "Це відео приватне.", "Dieses Video ist privat.", "Questo video è privato.", "Este vídeo es privado."],
    "err_unavailable": ["This video is unavailable.", "Це відео недоступне.", "Dieses Video ist nicht verfügbar.", "Questo video non è disponibile.", "Este vídeo no está disponible."],
    "err_unsupported": ["This link isn't supported.", "Це посилання не підтримується.", "Dieser Link wird nicht unterstützt.", "Questo link non è supportato.", "Este enlace no es compatible."],
    "err_network": ["Network problem. Check your internet connection and retry.", "Проблема з мережею. Перевірте з'єднання з інтернетом і повторіть.", "Netzwerkproblem. Prüfe deine Internetverbindung und versuche es erneut.", "Problema di rete. Controlla la connessione a Internet e riprova.", "Problema de red. Comprueba tu conexión a Internet y reinténtalo."],
    "err_failed": ["Download failed.", "Не вдалося завантажити.", "Download fehlgeschlagen.", "Download non riuscito.", "Error de descarga."],
    "err_no_info": ["yt-dlp returned no information for this link.", "yt-dlp не повернув відомостей про це посилання.", "yt-dlp hat keine Informationen zu diesem Link geliefert.", "yt-dlp non ha restituito informazioni per questo link.", "yt-dlp no devolvió información sobre este enlace."],
    "err_save": ["The file was downloaded but couldn't be saved to the download folder.", "Файл завантажено, але не вдалося зберегти його в папку для завантажень.", "Die Datei wurde geladen, konnte aber nicht im Download-Ordner gespeichert werden.", "Il file è stato scaricato ma non è stato possibile salvarlo nella cartella di download.", "El archivo se descargó, pero no se pudo guardar en la carpeta de descargas."],
    "err_storage_permission": ["UVD needs permission to save files. Allow it and retry.", "UVD потрібен дозвіл на збереження файлів. Надайте його й повторіть.", "UVD braucht die Berechtigung zum Speichern von Dateien. Erlaube sie und versuche es erneut.", "UVD ha bisogno del permesso per salvare i file. Concedilo e riprova.", "UVD necesita permiso para guardar archivos. Concédelo y reinténtalo."],
    # --- photos, the download folder and sharing
    "photos_gifs": ["Photos & GIFs", "Фото і GIF", "Fotos & GIFs", "Foto e GIF", "Fotos y GIF"],
    "photos_hint": ["Saves all photos and GIFs of a post from X, Instagram or TikTok.", "Зберігає всі фото та GIF із допису в X, Instagram чи TikTok.", "Speichert alle Fotos und GIFs eines Beitrags von X, Instagram oder TikTok.", "Salva tutte le foto e le GIF di un post di X, Instagram o TikTok.", "Guarda todas las fotos y GIF de una publicación de X, Instagram o TikTok."],
    "folder": ["Download folder", "Папка для завантажень", "Download-Ordner", "Cartella di download", "Carpeta de descargas"],
    "folder_hint": ["Everything you download or share to UVD is saved here.", "Сюди зберігається все, що ви завантажуєте або надсилаєте в UVD.", "Hier wird alles gespeichert, was du herunterlädst oder mit UVD teilst.", "Qui viene salvato tutto ciò che scarichi o condividi con UVD.", "Aquí se guarda todo lo que descargas o compartes con UVD."],
    "change_folder": ["Change", "Змінити", "Ändern", "Cambia", "Cambiar"],
    "default_folder": ["Back to Download/UVD", "Повернути Download/UVD", "Zurück zu Download/UVD", "Torna a Download/UVD", "Volver a Download/UVD"],
    "share_title": ["Share to UVD", "Надсилайте в UVD", "Mit UVD teilen", "Condividi con UVD", "Comparte con UVD"],
    "share_hint": ["In YouTube, TikTok, Instagram, X or a browser press Share and choose UVD. The download starts by itself and the file lands in your folder. A post without video is saved as photos and GIFs.", "У YouTube, TikTok, Instagram, X чи браузері натисніть «Поділитися» та виберіть UVD. Завантаження почнеться саме, а файл з'явиться у вашій папці. Допис без відео збережеться як фото та GIF.", "Tippe in YouTube, TikTok, Instagram, X oder im Browser auf „Teilen“ und wähle UVD. Der Download startet von selbst und die Datei landet in deinem Ordner. Ein Beitrag ohne Video wird als Fotos und GIFs gespeichert.", "In YouTube, TikTok, Instagram, X o nel browser premi «Condividi» e scegli UVD. Il download parte da solo e il file finisce nella tua cartella. Un post senza video viene salvato come foto e GIF.", "En YouTube, TikTok, Instagram, X o el navegador pulsa «Compartir» y elige UVD. La descarga empieza sola y el archivo acaba en tu carpeta. Una publicación sin vídeo se guarda como fotos y GIF."],
    "share_started": ["UVD: download started", "UVD: завантаження розпочато", "UVD: Download gestartet", "UVD: download avviato", "UVD: descarga iniciada"],
    "share_saving": ["UVD: saving the file", "UVD: зберігаю файл", "UVD: Datei wird gespeichert", "UVD: salvataggio del file", "UVD: guardando el archivo"],
    "share_no_link": ["UVD: there is no link in what was shared", "UVD: у надісланому немає посилання", "UVD: Im geteilten Inhalt ist kein Link", "UVD: nessun link in ciò che è stato condiviso", "UVD: no hay ningún enlace en lo compartido"],
    "shared_file": ["Shared file", "Надісланий файл", "Geteilte Datei", "File condiviso", "Archivo compartido"],
    "saving_file": ["Saving…", "Збереження…", "Wird gespeichert…", "Salvataggio…", "Guardando…"],
    "looking_photos": ["Looking for photos and GIFs…", "Пошук фото та GIF…", "Suche nach Fotos und GIFs…", "Ricerca di foto e GIF…", "Buscando fotos y GIF…"],
    "downloading_files": ["Downloading  ·  files: %1$s", "Завантаження  ·  файлів: %1$s", "Lädt herunter  ·  Dateien: %1$s", "Download  ·  file: %1$s", "Descargando  ·  archivos: %1$s"],
    "saved_files": ["Saved  ·  files: %1$s", "Збережено  ·  файлів: %1$s", "Gespeichert  ·  Dateien: %1$s", "Salvato  ·  file: %1$s", "Guardado  ·  archivos: %1$s"],
    "notif_results": ["Finished downloads", "Завершені завантаження", "Fertige Downloads", "Download completati", "Descargas terminadas"],
    "err_no_photos": ["No photos or GIFs found at this link. For a video, switch to Video.", "За цим посиланням не знайдено фото чи GIF. Для відео перемкніть на «Відео».", "Unter diesem Link wurden keine Fotos oder GIFs gefunden. Für ein Video wechsle zu „Video“.", "Nessuna foto o GIF trovata a questo link. Per un video, passa a «Video».", "No se encontraron fotos ni GIF en este enlace. Para un vídeo, cambia a «Vídeo»."],
    "err_nothing_found": ["Nothing to download was found at this link: no video, photos or GIFs.", "За цим посиланням не знайдено нічого для завантаження: ні відео, ні фото, ні GIF.", "Unter diesem Link wurde nichts zum Herunterladen gefunden: weder Video noch Fotos oder GIFs.", "A questo link non è stato trovato nulla da scaricare: né video, né foto, né GIF.", "No se encontró nada para descargar en este enlace: ni vídeo, ni fotos, ni GIF."],
    "err_post_not_found": ["Post not found, or it isn't public.", "Допис не знайдено або він не публічний.", "Beitrag nicht gefunden oder nicht öffentlich.", "Post non trovato, oppure non è pubblico.", "Publicación no encontrada, o no es pública."],
    "engine_updating": ["Updating yt-dlp, the download engine, to its newest version…", "Оновлення yt-dlp, рушія завантажень, до найновішої версії…", "yt-dlp, die Download-Engine, wird auf die neueste Version aktualisiert…", "Aggiornamento di yt-dlp, il motore dei download, all'ultima versione…", "Actualizando yt-dlp, el motor de descargas, a la última versión…"],
    "waiting_update": ["Waiting for the yt-dlp update…", "Очікування оновлення yt-dlp…", "Warte auf das yt-dlp-Update…", "In attesa dell'aggiornamento di yt-dlp…", "Esperando la actualización de yt-dlp…"],
    "err_gone": ["TikTok won't show this post: it was deleted, or it's private or not available in your country.", "TikTok не показує цей допис: його видалено, або він приватний чи недоступний у вашій країні.", "TikTok zeigt diesen Beitrag nicht an: Er wurde gelöscht, ist privat oder in deinem Land nicht verfügbar.", "TikTok non mostra questo post: è stato eliminato, oppure è privato o non disponibile nel tuo paese.", "TikTok no muestra esta publicación: se eliminó, o es privada o no está disponible en tu país."],
    "err_no_app": ["No app on this device can open this file.", "На цьому пристрої немає застосунку, який відкриє цей файл.", "Keine App auf diesem Gerät kann diese Datei öffnen.", "Nessuna app su questo dispositivo può aprire questo file.", "Ninguna app de este dispositivo puede abrir este archivo."],
}

# Not translated: names.
FIXED = {"app_name": "UVD by Y. Pylypchuk", "app_short": "UVD", "by_author": "by Y. Pylypchuk"}


def esc(s):
    s = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    return s.replace("\\", "\\\\").replace("'", "\\'").replace('"', '\\"')


def placeholders(s):
    import re
    return sorted(re.findall(r"%\d\$[sd]", s))


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    for key, row in T.items():
        assert len(row) == len(LANGS), key
        for text in row:
            assert text.strip(), key
            assert placeholders(text) == placeholders(row[0]), f"placeholders differ in {key}"
    for i, lang in enumerate(LANGS):
        folder = os.path.join(root, "app", "src", "main", "res", "values" + ("-" + lang if lang else ""))
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "strings.xml"), "w", encoding="utf-8", newline="\n") as f:
            f.write('<?xml version="1.0" encoding="utf-8"?>\n<!-- Written by tools/gen_strings.py: edit the table there, not this file. -->\n<resources>\n')
            if not lang:
                for key, text in FIXED.items():
                    f.write(f'    <string name="{key}" translatable="false">{esc(text)}</string>\n')
            for key, row in T.items():
                f.write(f'    <string name="{key}">{esc(row[i])}</string>\n')
            f.write("</resources>\n")
    print(f"Wrote {len(T)} texts for {len(LANGS)} languages")


if __name__ == "__main__":
    main()
