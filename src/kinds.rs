//! The types of file in the Save as window.
use super::*;

/// What each type is called, and its extensions. The first one is added to a name
/// without any.
#[rustfmt::skip]
const KINDS: &[(&str, &str)] = &[
    ("Normal text file", "txt"),
    ("Flash ActionScript file", "as mx"),
    ("Ada file", "ada ads adb"),
    ("Assembly language source file", "asm"),
    ("Abstract Syntax Notation One file", "mib"),
    ("Active Server Pages script file", "asp"),
    ("AutoIt", "au3"),
    ("AviSynth scripts files", "avs avsi"),
    ("BaanC file", "bc cln"),
    ("Unix script file", "sh bash bsh csh zsh ksh bash_profile bashrc profile"),
    ("Batch file", "bat cmd nt"),
    ("BlitzBasic file", "bb"),
    ("C source file", "c lex"),
    ("Categorical Abstract Machine Language", "ml mli sml thy"),
    ("CMake file", "cmake"),
    ("Common Business Oriented Language", "cbl cbd cdb cdc cob"),
    ("Csound file", "orc sco csd"),
    ("CoffeeScript file", "coffee litcoffee"),
    ("Comma-separated values", "csv"),
    ("C++ source file", "cpp h hpp hxx cxx cc ino"),
    ("C# source file", "cs"),
    ("Cascade Style Sheets file", "css"),
    ("D programming language", "d"),
    ("Diff file", "diff patch"),
    ("Erlang file", "erl hrl"),
    ("ESCRIPT file", "src em"),
    ("Forth file", "forth"),
    ("Fortran free form source file", "f90 f for f95 f2k f23"),
    ("Fortran fixed form source file", "f77"),
    ("FreeBasic file", "bas bi"),
    ("Gui4Cli file", "gui"),
    ("Haskell", "hs lhs las"),
    ("Hyper Text Markup Language file", "html htm shtml shtm xhtml xht hta"),
    ("MS ini file", "ini inf url wer"),
    ("Inno Setup script", "iss"),
    ("Intel HEX binary data", "hex"),
    ("Java source file", "java"),
    ("JavaScript file", "js jsm jsx ts tsx"),
    ("JSON file", "json"),
    ("JavaServer Pages script file", "jsp"),
    ("KiXtart file", "kix"),
    ("Kotlin file", "kt kts"),
    ("List Processing language file", "lsp lisp"),
    ("LaTeX file", "tex sty"),
    ("Lua source file", "lua"),
    ("Makefile", "mak mk"),
    ("MATrix LABoratory", "m"),
    ("MMIXAL file", "mms"),
    ("Extended crontab file", "tab spf"),
    ("MSDOS Style/ASCII Art", "nfo"),
    ("Nullsoft Scriptable Install System script file", "nsi nsh"),
    ("OScript source file", "osx"),
    ("Objective-C source file", "mm"),
    ("Pascal source file", "pas pp p inc lpr"),
    ("Perl source file", "pl pm plx"),
    ("PHP Hypertext Preprocessor file", "php php3 php4 php5 phps phpt phtml"),
    ("PostScript file", "ps"),
    ("Windows PowerShell", "ps1 psm1"),
    ("Properties file", "properties"),
    ("PureBasic file", "pb"),
    ("Python file", "py pyw"),
    ("R programming language", "r s splus"),
    ("REBOL file", "reb r"),
    ("Registry file", "reg"),
    ("Windows Resource file", "rc"),
    ("Ruby file", "rb rbw"),
    ("Rust file", "rs"),
    ("Scheme file", "scm smd ss"),
    ("Smalltalk file", "st"),
    ("Spice file", "scp out"),
    ("Structured Query Language file", "sql"),
    ("Motorola S-Record binary data", "mot srec"),
    ("Swift file", "swift"),
    ("Tool Command Language file", "tcl"),
    ("Tektronix extended HEX binary data", "tek"),
    ("TeX file", "tex"),
    ("Visual Basic file", "vb vbs"),
    ("txt2tags file", "t2t"),
    ("Verilog file", "v sv vh svh"),
    ("VHSIC Hardware Description Language file", "vhd vhdl"),
    ("Visual Prolog file", "pro cl i pack ph"),
    ("eXtensible Markup Language file", "xml xaml xsl xslt xsd xul kml svg mxml xsml wsdl xlf xliff"),
    ("YAML Ain't Markup Language", "yml yaml"),
    ("ErrorList", "err"),
    ("Go source file", "go"),
    ("Hollywood script", "hws"),
    ("JSON5 file", "json5 jsonc"),
    ("Microsoft Transact-SQL (SQL Server) file", "tsql"),
    ("Nim file", "nim"),
    ("GDScript file", "gd"),
    ("Raku source file", "raku rakumod rakudoc rakutest p6 pm6 pod6"),
    ("SAS file", "sas"),
    ("Tom's Obvious Minimal Language file", "toml"),
    ("TypeScript file", "ts tsx"),
    ("Markdown", "md markdown"),
];
/// The list in the form that Windows takes, with "All types" first.
pub fn filter() -> String {
    let mut all = locale::text("All types") + " (*.*)\0*.*\0";
    for (name, files) in KINDS {
        let files = format!("*.{}", files.replace(' ', ";*."));
        all += &format!("{} ({files})\0{files}\0", locale::word(name));
    }
    all
}
/// The place in that list, counted from 1, for a file with this name. Without a name
/// it follows the language.
pub fn place(name: &str, lang: &lang::Lang) -> u32 {
    let ext = match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_lowercase(),
        None if name.is_empty() => lang.ext().into(),
        None => return 1,
    };
    let has = |k: &&str| k.split(' ').any(|e| e == ext);
    // Where it comes first says more, so a .ts file is TypeScript and not JavaScript.
    let first = |k: &&str| k.split(' ').next() == Some(&ext);
    let files = || KINDS.iter().map(|k| k.1);
    let at = files().position(|k| first(&k));
    at.or_else(|| files().position(|k| has(&k)))
        .map_or(1, |i| i as u32 + 2)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starts_with_the_type_of_the_file() {
        let name = |file: &str, lang: &str| {
            let list = filter();
            let i = place(file, lang::named(lang).unwrap()) as usize;
            let name = list.split('\0').nth((i - 1) * 2).unwrap();
            name.split(" (*").next().unwrap().to_owned()
        };
        for (file, lang, want) in [
            ("", "Plain text", "Normal text file"),
            ("", "Rust", "Rust file"),
            ("", "Shell", "Unix script file"),
            ("", "HTML", "Hyper Text Markup Language file"),
            ("a.b.PY", "Plain text", "Python file"),
            ("a.ts", "TypeScript", "TypeScript file"),
            ("a.hpp", "C++", "C++ source file"),
            ("Makefile", "Makefile", "All types"),
            ("a.zzz", "Plain text", "All types"),
        ] {
            assert_eq!(name(file, lang), want, "{file} {lang}");
        }
        // Every language of SwiftPad has a type.
        for l in lang::all() {
            assert_ne!(place("", l), 1, "{}", l.name);
        }
    }
}
