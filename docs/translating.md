# Translating SwiftPad

SwiftPad comes in English, Brazilian Portuguese and Simplified Chinese. Each language is one text file, and you can try yours without building anything.

## Try a translation

1. Copy [`languages/pt-BR.po`](../languages/pt-BR.po) to `%LOCALAPPDATA%\SwiftPad\languages`. Make that folder if it isn't there.
2. Rename the file for your language, such as `de.po` for German or `fr-CA.po` for French in Canada.
3. Change the two lines at the top. `Language` is that same short name, and `X-Name` is what the menu shows:

   ```
   "Language: de\n"
   "X-Name: Deutsch\n"
   ```

4. Translate the texts, and save the file as UTF-8. Any text editor works, and so does [Poedit](https://poedit.net).
5. Restart SwiftPad and choose your language in Settings > SwiftPad language.

Restart SwiftPad after you change the file. To improve a language that is already there, put your copy in the same folder under the same short name. It is then used in place of the built-in one.

## How the texts work

`msgid` is the English text and stays as it is. `msgstr` is yours:

```
msgid "Open folder"
msgstr "Ordner öffnen"
```

- A text that is missing or empty shows in English, so you don't have to do everything at once.
- Parts in braces, such as `{}` or `{name}`, are filled in while SwiftPad runs. Keep all of them. Named ones can go in another order. If there is more than one `{}`, write `{0}` for the first and `{1}` for the second to swap them.
- Keep `\n`, which starts a new line, and `\"`, which is a quotation mark.
- Short texts are best for buttons and menus. Windows get wider if they have to, but not without end.

## Send it in

Open an [issue](https://github.com/888slln/SwiftPad/issues) and attach the file, or send a pull request that adds it to `languages`. A new file also needs a line in `src/locale.rs`, next to the others. If you leave that out, it gets added for you. `cargo test` checks that no text is missing and that all the parts in braces are there.
