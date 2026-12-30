//! Language table: lexer, file types, comment markers, keywords and colours.
use std::{cell::RefCell, path::Path};

#[derive(Clone, Copy, PartialEq)]
pub enum Role {
    Comment,
    Number,
    Text,
    Keyword,
    Type,
    Func,
    Mark,
    Error,
}
use Role::*;
impl Role {
    pub fn color(self, dark: bool) -> u32 {
        let (light, night) = match self {
            Comment => (0x66758a, 0x74829a),
            Number => (0x945219, 0xf0b27c),
            Text => (0x007566, 0x86dcca),
            Keyword => (0x6e43be, 0xc4a9ff),
            Type => (0x0c6f8c, 0x7fcbe6),
            Func => (0x2560b4, 0x8ab6ff),
            Mark => (0x5b6479, 0xa4adc4),
            Error => (0xc02a45, 0xff7d8f),
        };
        if dark {
            night
        } else {
            light
        }
    }
}
// The editor starts out as plain text.
impl Default for &'static Lang {
    fn default() -> Self {
        plain()
    }
}
type Styles = &'static [(Role, &'static [usize])];
pub struct Lang {
    pub name: &'static str,
    pub lexer: &'static str,
    /// Extensions, or complete lowercase file names, separated by spaces.
    files: &'static str,
    pub line: &'static str,
    pub block: (&'static str, &'static str),
    /// Lexer keyword sets as (set number, words).
    pub words: &'static [(usize, &'static str)],
    pub styles: Styles,
    pub added: Option<Added>,
}
/// What a plugin brings along for its own language.
pub struct Added {
    /// Its function that makes a lexer.
    pub create: usize,
    pub looks: Vec<Look>,
}
pub struct Look {
    pub style: usize,
    pub ink: Option<u32>,
    pub back: Option<u32>,
    /// 1 for bold, 2 for italic and 4 for underlined.
    pub font: u32,
}
const C: Styles = &[
    (Comment, &[1, 2, 3, 15, 17, 18, 23, 24]),
    (Number, &[4]),
    (Keyword, &[5]),
    (Text, &[6, 7, 12, 13, 14, 20, 21, 22]),
    (Func, &[9]),
    (Mark, &[10]),
    (Type, &[16, 19]),
];
const HTML: Styles = &[
    (Comment, &[9, 20, 29, 42, 43, 44, 124, 125]),
    (Keyword, &[1, 2, 11, 14, 47, 121]),
    (Func, &[3, 4, 12, 13, 18, 123]),
    (Number, &[5, 10, 45, 122]),
    (Text, &[6, 7, 17, 19, 48, 49, 52, 119, 120]),
    (Mark, &[50, 127]),
    (Type, &[21, 126]),
];
const SLASH: (&str, &str) = ("/*", "*/");
const ANGLE: (&str, &str) = ("<!--", "-->");
const NONE: (&str, &str) = ("", "");
const fn lang(
    name: &'static str,
    lexer: &'static str,
    files: &'static str,
    line: &'static str,
    block: (&'static str, &'static str),
    words: &'static [(usize, &'static str)],
    styles: Styles,
) -> Lang {
    Lang {
        name,
        lexer,
        files,
        line,
        block,
        words,
        styles,
        added: None,
    }
}
const JS: &str = "abstract any as async await boolean break case catch class const constructor continue debugger declare default delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let namespace never new null number object of private protected public readonly return set static string super switch symbol this throw true try type typeof undefined unknown var void while with yield";
static LANGS: &[Lang] = &[
    lang("Plain text", "", "txt log text", "", NONE, &[], &[]),
    lang("Batch", "batch", "bat cmd nt", "REM", NONE, &[(0, "assoc break call cd chdir cls cmd color copy date del dir do echo else endlocal erase errorlevel exist exit for ftype goto if in md mkdir mklink move not nul off on path pause popd prompt pushd rd ren rename rmdir set setlocal shift start time title type ver verify vol")],
        &[(Comment, &[1]), (Keyword, &[2]), (Func, &[3]), (Mark, &[4, 7]), (Type, &[5]), (Number, &[6])]),
    lang("C", "cpp", "c h", "//", SLASH, &[(0, "auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while _Bool _Static_assert"), (1, "FILE NULL bool false int16_t int32_t int64_t int8_t intptr_t ptrdiff_t size_t ssize_t true uint16_t uint32_t uint64_t uint8_t uintptr_t wchar_t")], C),
    lang("C#", "cpp", "cs csx", "//", SLASH, &[(0, "abstract as async await base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach get goto if implicit in init int interface internal is lock long namespace new null object operator out override params partial private protected public readonly record ref return sbyte sealed set short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using value var virtual void volatile when where while with yield")], C),
    lang("C++", "cpp", "cpp cxx cc hpp hxx hh inl ino", "//", SLASH, &[(0, "alignas alignof asm auto bool break case catch char class co_await co_return co_yield concept const const_cast consteval constexpr constinit continue decltype default delete do double dynamic_cast else enum explicit export extern false final float for friend goto if inline int long mutable namespace new noexcept nullptr operator override private protected public register reinterpret_cast requires return short signed sizeof static static_assert static_cast struct switch template this thread_local throw true try typedef typeid typename union unsigned using virtual void volatile while"), (1, "array int16_t int32_t int64_t int8_t map optional pair set shared_ptr size_t std string string_view uint16_t uint32_t uint64_t uint8_t unique_ptr unordered_map variant vector")], C),
    lang("CMake", "cmake", "cmake cmakelists.txt", "#", NONE, &[(0, "add_custom_command add_custom_target add_definitions add_dependencies add_executable add_library add_subdirectory add_test cmake_minimum_required configure_file else elseif enable_testing endforeach endfunction endif endmacro endwhile execute_process file find_file find_library find_package find_path find_program foreach function get_filename_component get_property if include include_directories install list macro math message option project return set set_property set_target_properties string target_compile_definitions target_compile_features target_compile_options target_include_directories target_link_libraries unset while")],
        &[(Comment, &[1]), (Text, &[2, 3, 4, 13]), (Keyword, &[5, 9, 10, 11, 12]), (Type, &[6, 8]), (Func, &[7]), (Number, &[14])]),
    lang("CSS", "css", "css scss less", "", SLASH, &[(0, "align-content align-items align-self animation background background-color background-image background-position background-size border border-bottom border-collapse border-color border-left border-radius border-right border-top bottom box-shadow box-sizing clear color column-gap content cursor display fill filter flex flex-basis flex-direction flex-grow flex-shrink flex-wrap float font font-family font-size font-style font-weight gap grid grid-area grid-column grid-gap grid-row grid-template-columns grid-template-rows height justify-content justify-items left letter-spacing line-height list-style margin margin-bottom margin-left margin-right margin-top max-height max-width min-height min-width object-fit opacity order outline overflow overflow-x overflow-y padding padding-bottom padding-left padding-right padding-top pointer-events position right row-gap stroke text-align text-decoration text-overflow text-transform top transform transition user-select vertical-align visibility white-space width word-break z-index")],
        &[(Keyword, &[1]), (Func, &[2, 10]), (Type, &[3, 4, 17, 18, 19, 20, 21, 23]), (Mark, &[5]), (Type, &[6, 7, 15]), (Number, &[8]), (Comment, &[9]), (Error, &[11]), (Keyword, &[12, 22]), (Text, &[13, 14, 16])]),
    lang("Diff", "diff", "diff patch", "", NONE, &[], &[(Comment, &[1]), (Keyword, &[2, 3]), (Func, &[4]), (Error, &[5, 8, 10]), (Text, &[6, 9, 11]), (Number, &[7])]),
    lang("Go", "cpp", "go", "//", SLASH, &[(0, "break case chan const continue default defer else fallthrough false for func go goto if import interface iota map nil package range return select struct switch true type var"), (1, "any append bool byte cap clear close complex128 complex64 copy delete error float32 float64 int int16 int32 int64 int8 len make max min new panic print println recover rune string uint uint16 uint32 uint64 uint8 uintptr")], C),
    lang("HTML", "hypertext", "html htm xhtml shtml vue svelte", "", ANGLE, &[(0, "a abbr address article aside audio b blockquote body br button canvas caption code col div dl dt dd em embed fieldset figure figcaption footer form h1 h2 h3 h4 h5 h6 head header hr html i iframe img input label legend li link main meta nav ol option p picture pre script section select small source span strong style sub summary sup svg table tbody td template textarea tfoot th thead title tr u ul video"), (1, JS)], HTML),
    lang("INI", "props", "ini inf cfg conf properties reg url editorconfig gitconfig env", ";", NONE, &[], &[(Comment, &[1]), (Keyword, &[2]), (Mark, &[3]), (Text, &[4]), (Type, &[5])]),
    lang("Java", "cpp", "java", "//", SLASH, &[(0, "abstract assert boolean break byte case catch char class const continue default do double else enum extends false final finally float for if implements import instanceof int interface long native new null package permits private protected public record return sealed short static strictfp super switch synchronized this throw throws transient true try var void volatile while yield"), (1, "Boolean Byte Character Double Exception Float Integer List Long Map Math Object Optional Override Runnable Set Short String StringBuilder System Thread")], C),
    lang("JavaScript", "cpp", "js mjs cjs jsx", "//", SLASH, &[(0, JS), (1, "Array BigInt Boolean Date Error JSON Map Math Number Object Promise Proxy RegExp Set String Symbol WeakMap console document fetch globalThis module process require window")], C),
    lang("JSON", "json", "json jsonc json5 webmanifest ipynb", "//", SLASH, &[(0, "true false null")],
        &[(Number, &[1]), (Text, &[2, 9, 10]), (Error, &[3, 13]), (Type, &[4]), (Func, &[5]), (Comment, &[6, 7]), (Mark, &[8]), (Keyword, &[11, 12])]),
    lang("Kotlin", "cpp", "kt kts", "//", SLASH, &[(0, "abstract annotation as break by catch class companion const constructor continue data do else enum false final finally for fun if import in init inline interface internal is lateinit null object open operator out override package private protected public return sealed super suspend this throw true try typealias val var vararg when where while"), (1, "Any Array Boolean Byte Char Double Float Int List Long Map MutableList MutableMap Nothing Set Short String Unit")], C),
    lang("Lua", "lua", "lua", "--", ("--[[", "]]"), &[(0, "and break do else elseif end false for function goto if in local nil not or repeat return then true until while"), (1, "assert error getmetatable io ipairs math next os pairs pcall print require select setmetatable string table tonumber tostring type")],
        &[(Comment, &[1, 2, 3]), (Number, &[4]), (Keyword, &[5]), (Text, &[6, 7, 8]), (Func, &[9]), (Mark, &[10]), (Error, &[12]), (Type, &[13])]),
    lang("Makefile", "makefile", "mk mak makefile gnumakefile", "#", NONE, &[], &[(Comment, &[1]), (Func, &[2]), (Type, &[3]), (Mark, &[4]), (Keyword, &[5]), (Error, &[9])]),
    lang("Markdown", "markdown", "md markdown mdown", "", ANGLE, &[],
        &[(Keyword, &[6, 7, 8, 9, 10, 11]), (Number, &[2, 3]), (Type, &[4, 5]), (Mark, &[13, 14, 17]), (Comment, &[15, 16]), (Func, &[18]), (Text, &[12, 19, 20, 21])]),
    lang("Pascal", "pascal", "pas pp dpr lpr", "//", ("{", "}"), &[(0, "and array as asm begin boolean byte case char class const constructor destructor div do downto else end except exports false file finalization finally for function goto if implementation in inherited initialization inline integer interface is label library mod nil not object of on or out packed procedure program property raise real record repeat resourcestring set shl shr string then threadvar to true try type unit until uses var while with xor")],
        &[(Comment, &[2, 3, 4]), (Func, &[5, 6]), (Number, &[7, 8]), (Keyword, &[9]), (Text, &[10, 12]), (Error, &[11]), (Mark, &[13])]),
    lang("Perl", "perl", "pl pm t", "#", NONE, &[(0, "and chomp chop close defined delete die do each else elsif eval exists exit for foreach goto grep if join keys last length local lc map my ne next no not open or our package pop print printf push qw redo ref require return reverse scalar shift sort splice split sprintf sub substr uc undef unless unshift until use values wantarray warn while xor")],
        &[(Comment, &[2, 3]), (Number, &[4]), (Keyword, &[5]), (Text, &[6, 7, 17, 18, 23, 24, 25, 26, 27, 28, 29, 30]), (Mark, &[8, 10]), (Func, &[9]), (Type, &[12, 13, 14, 15]), (Error, &[1])]),
    lang("PHP", "hypertext", "php phtml", "//", SLASH, &[(1, JS), (4, "abstract and array as break case catch class clone const continue declare default do echo else elseif empty enum extends false final finally fn for foreach function global goto if implements include include_once instanceof interface isset list match namespace new null or print private protected public readonly require require_once return static switch throw trait true try unset use var while xor yield")], HTML),
    lang("PowerShell", "powershell", "ps1 psm1 psd1", "#", ("<#", "#>"), &[(0, "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach from function hidden if in param process return static switch throw trap try until using while"), (1, "add-content add-type clear-host convertfrom-json convertto-json copy-item export-csv foreach-object format-list format-table get-childitem get-command get-content get-date get-item get-itemproperty get-process get-service import-csv import-module invoke-expression invoke-restmethod invoke-webrequest join-path measure-object move-item new-item new-object out-file out-null read-host remove-item rename-item resolve-path select-object select-string set-content set-item set-itemproperty set-location sort-object split-path start-process start-sleep stop-process test-path where-object write-error write-host write-output write-warning")],
        &[(Comment, &[1, 13, 16]), (Text, &[2, 3, 14, 15]), (Number, &[4]), (Type, &[5]), (Mark, &[6]), (Keyword, &[8]), (Func, &[9, 10, 11])]),
    lang("Python", "python", "py pyw pyi", "#", NONE, &[(0, "False None True and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield"), (1, "Exception KeyError TypeError ValueError __init__ __name__ abs all any bool bytes callable cls dict dir enumerate filter float format frozenset getattr hasattr hash id input int isinstance issubclass iter len list map max min next object open ord print property range repr reversed round self set setattr slice sorted staticmethod str sum super tuple type zip")],
        &[(Comment, &[1, 12]), (Number, &[2]), (Text, &[3, 4, 6, 7, 16, 17, 18, 19]), (Keyword, &[5]), (Func, &[8, 9, 15]), (Mark, &[10]), (Error, &[13]), (Type, &[14])]),
    lang("R", "r", "r rmd", "#", NONE, &[(0, "FALSE Inf NA NULL NaN TRUE break else for function if in next repeat return while"), (1, "apply c cat data.frame lapply length library list matrix mean names paste plot print rep sapply seq sum summary table vector")],
        &[(Comment, &[1]), (Keyword, &[2]), (Type, &[3, 4]), (Number, &[5]), (Text, &[6, 7]), (Mark, &[8])]),
    lang("Ruby", "ruby", "rb rake gemspec gemfile rakefile", "#", NONE, &[(0, "BEGIN END alias and attr_accessor attr_reader attr_writer begin break case class def defined do else elsif end ensure extend false for if in include loop module next nil not or private protected public puts raise redo require require_relative rescue retry return self super then true undef unless until when while yield")],
        &[(Error, &[1]), (Comment, &[2, 3]), (Number, &[4]), (Keyword, &[5]), (Text, &[6, 7, 12, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28]), (Func, &[8, 9, 15]), (Mark, &[10]), (Type, &[13, 14, 16, 17])]),
    lang("Rust", "rust", "rs", "//", SLASH, &[(0, "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type union unsafe use where while"), (1, "Arc Box Cell Err HashMap None Ok Option Path PathBuf Rc RefCell Result Self Some String Vec bool char f32 f64 i128 i16 i32 i64 i8 isize str u128 u16 u32 u64 u8 usize")],
        &[(Comment, &[1, 2, 3, 4]), (Number, &[5]), (Keyword, &[6]), (Type, &[7, 8, 9, 10, 11, 12]), (Text, &[13, 14, 15, 21, 22, 23]), (Mark, &[16]), (Number, &[18]), (Func, &[19]), (Error, &[20])]),
    lang("Shell", "bash", "sh bash zsh ksh bashrc profile", "#", NONE, &[(0, "alias awk break case cat cd chmod continue cp curl cut declare do done echo elif else esac eval exec exit export false fi find for function getopts grep if in kill let local ls mkdir mv popd printf pushd pwd read readonly return rm sed select set shift sleep sort source sudo tail tar test then touch trap true type umask unset until wait while xargs")],
        &[(Error, &[1]), (Comment, &[2]), (Number, &[3]), (Keyword, &[4]), (Text, &[5, 6, 12, 13]), (Mark, &[7]), (Type, &[9, 10]), (Func, &[11])]),
    lang("SQL", "sql", "sql ddl dml", "--", SLASH, &[(0, "add all alter and any as asc auto_increment begin between by cascade case cast check coalesce column commit constraint create cross cursor database declare default delete desc distinct drop else end exists explain false fetch for foreign from full function grant group having if in index inner insert intersect into is join key left like limit not null offset on or order outer over partition primary procedure references replace return returning revoke right rollback row rows select set table then to top transaction trigger true truncate union unique update use using values view when where while with"), (1, "bigint binary bit blob boolean char date datetime decimal double float int integer json jsonb money nchar numeric nvarchar real serial smallint text time timestamp tinyint uuid varbinary varchar")],
        &[(Comment, &[1, 2, 3, 13, 15, 17, 18]), (Number, &[4]), (Keyword, &[5]), (Text, &[6, 7]), (Func, &[8, 9]), (Mark, &[10]), (Type, &[16, 19, 20, 21, 22])]),
    lang("Swift", "cpp", "swift", "//", SLASH, &[(0, "actor as associatedtype async await break case catch class continue default defer deinit do else enum extension fallthrough false fileprivate final for func guard if import in init inout internal is lazy let mutating nil open operator override private protocol public repeat required rethrows return self some static struct subscript super switch throw throws true try typealias unowned var weak where while"), (1, "Any Array Bool Character Dictionary Double Error Float Int Int64 Optional Result Self Set String UInt Void")], C),
    lang("TOML", "toml", "toml lock", "#", NONE, &[(0, "true false inf nan")],
        &[(Comment, &[1]), (Keyword, &[3, 5]), (Number, &[4, 14]), (Type, &[2, 6]), (Error, &[7]), (Mark, &[8]), (Text, &[9, 10, 11, 12]), (Func, &[13])]),
    lang("TypeScript", "cpp", "ts tsx mts cts", "//", SLASH, &[(0, JS), (1, "Array Date Error Map Math Partial Pick Promise Record RegExp Set String console document process window")], C),
    lang("Visual Basic", "vb", "vb vbs bas frm cls", "'", NONE, &[(0, "addhandler and andalso as boolean byref byte byval call case catch class const date decimal dim do double each else elseif end enum erase error event exit false finally for friend function get goto handles if implements imports in inherits integer interface is isnot let lib like long loop me mod module mybase namespace new next not nothing object of on operator option optional or orelse overloads overridable overrides paramarray partial private property protected public raiseevent readonly redim rem resume return select set shadows shared short single static step stop string structure sub then throw to true try typeof until using when while with xor")],
        &[(Comment, &[1]), (Number, &[2, 8]), (Keyword, &[3]), (Text, &[4]), (Func, &[5]), (Mark, &[6]), (Error, &[9])]),
    lang("XML", "xml", "xml xaml svg xsd xsl xslt csproj vbproj vcxproj props targets config resx plist rss nuspec manifest", "", ANGLE, &[], HTML),
    lang("YAML", "yaml", "yml yaml", "#", NONE, &[(0, "true false yes no null on off")],
        &[(Comment, &[1]), (Type, &[2]), (Keyword, &[3, 6]), (Number, &[4]), (Func, &[5]), (Error, &[8]), (Mark, &[9])]),
];
thread_local! {
    static ADDED: RefCell<Vec<&'static Lang>> = const { RefCell::new(vec![]) };
}
pub fn plain() -> &'static Lang {
    &LANGS[0]
}
/// The languages that come with SwiftPad, then those of plugins.
pub fn all() -> Vec<&'static Lang> {
    LANGS
        .iter()
        .chain(ADDED.with(|v| v.borrow().clone()))
        .collect()
}
pub fn count() -> usize {
    LANGS.len() + ADDED.with(|v| v.borrow().len())
}
pub fn get(i: usize) -> Option<&'static Lang> {
    let added = |i| ADDED.with(|v| v.borrow().get(i).copied());
    LANGS.get(i).or_else(|| added(i - LANGS.len()))
}
pub fn named(name: &str) -> Option<&'static Lang> {
    all().into_iter().find(|l| l.name == name)
}
/// The number of a language in `all`.
pub fn place(l: &Lang) -> usize {
    let all = all();
    all.iter().position(|v| std::ptr::eq(*v, l)).unwrap_or(0)
}
/// The number of a language among those of plugins.
pub fn place_added(l: &Lang) -> Option<usize> {
    place(l).checked_sub(LANGS.len())
}
pub fn get_added(i: usize) -> Option<&'static Lang> {
    get(LANGS.len() + i)
}
/// Add the languages of a plugin, as described in its XML file for Notepad++.
pub fn add(xml: &str, names: &[String], create: usize) {
    let tags = tags(xml);
    for name in names.iter().filter(|n| named(n).is_none()) {
        let mut files = vec![];
        let (mut line, mut block) = ("", NONE);
        let mut words = vec![];
        let mut looks = vec![];
        let mut mine = false;
        for t in &tags {
            let get = |key: &str| t.find(key).unwrap_or("");
            match t.name {
                "Language" | "LexerType" => {
                    mine = get("name").eq_ignore_ascii_case(name);
                    if mine {
                        files.extend(get("ext").split_whitespace().map(str::to_lowercase))
                    }
                    if mine && t.name == "Language" {
                        line = get("commentLine");
                        block = (get("commentStart"), get("commentEnd"));
                    }
                }
                "Keywords" if mine => {
                    const SETS: [&str; 9] = [
                        "instre1", "instre2", "type1", "type2", "type3", "type4", "type5", "type6",
                        "type7",
                    ];
                    let set = SETS.iter().position(|s| *s == get("name"));
                    if let Some(set) = set.filter(|_| !t.text.trim().is_empty()) {
                        words.push((set, keep(t.text)))
                    }
                }
                "WordsStyle" if mine => {
                    let color = |key| u32::from_str_radix(get(key), 16).ok();
                    if let Ok(style) = get("styleID").parse() {
                        looks.push(Look {
                            style,
                            ink: color("fgColor"),
                            back: color("bgColor"),
                            font: get("fontStyle").parse().unwrap_or(0),
                        })
                    }
                }
                _ => {}
            }
        }
        let name = keep(name);
        let l = Lang {
            name,
            lexer: name,
            files: keep(&files.join(" ")),
            line: keep(line),
            block: (keep(block.0), keep(block.1)),
            words: Vec::leak(words),
            styles: &[],
            added: Some(Added { create, looks }),
        };
        ADDED.with(|v| v.borrow_mut().push(Box::leak(Box::new(l))));
    }
}
/// Languages stay until SwiftPad closes.
fn keep(text: &str) -> &'static str {
    let text = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |t, (from, to)| t.replace(from, to));
    String::leak(text)
}
struct Tag<'a> {
    name: &'a str,
    /// The part of it with the attributes, and the text after it.
    inside: &'a str,
    text: &'a str,
}
impl<'a> Tag<'a> {
    fn find(&self, key: &str) -> Option<&'a str> {
        let mut rest = self.inside;
        while let Some((name, after)) = rest.split_once('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (value, next) = after[1..].split_once(quote)?;
            if name.trim() == key {
                return Some(value);
            }
            rest = next;
        }
        None
    }
}
/// The opening tags of an XML file, without the ones in comments.
fn tags(xml: &str) -> Vec<Tag<'_>> {
    let mut all = vec![];
    let mut rest = xml;
    while let Some((_, after)) = rest.split_once('<') {
        if let Some(after) = after.strip_prefix("!--") {
            rest = after.split_once("-->").map_or("", |v| v.1);
            continue;
        }
        let Some((tag, next)) = after.split_once('>') else {
            break;
        };
        rest = next;
        if !tag.starts_with(['/', '?', '!']) {
            let tag = tag.trim_end_matches('/');
            let (name, inside) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
            let text = next.split('<').next().unwrap_or("");
            all.push(Tag { name, inside, text })
        }
    }
    all
}
pub fn detect(path: Option<&Path>) -> &'static Lang {
    let Some(name) = path.and_then(|p| p.file_name()) else {
        return plain();
    };
    let name = name.to_string_lossy().to_ascii_lowercase();
    let ext = name.rsplit_once('.').map_or("", |v| v.1);
    let all = all();
    let find = |key: &str| {
        // A plugin for a type of file knows more about it.
        let mut all = all.iter().rev();
        all.find(|l| !key.is_empty() && l.files.split(' ').any(|v| v == key))
            .copied()
    };
    // Complete names win, so CMakeLists.txt is not treated as a text file.
    find(&name).or_else(|| find(ext)).unwrap_or(plain())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_names_and_extensions() {
        for (file, want) in [
            ("main.rs", "Rust"),
            ("CMakeLists.txt", "CMake"),
            ("Makefile", "Makefile"),
            ("notes.TXT", "Plain text"),
            ("a.b.py", "Python"),
            (".bashrc", "Shell"),
            ("unknown.zzz", "Plain text"),
            ("noextension", "Plain text"),
        ] {
            assert_eq!(detect(Some(Path::new(file))).name, want, "{file}");
        }
        assert_eq!(detect(None).name, "Plain text");
    }
    #[test]
    fn plugins_add_languages() {
        let xml = r#"<?xml version="1.0"?><NotepadPlus><Languages>
            <Language name="Other" ext="zz"/>
            <Language name="Mine" ext="mine md" commentLine="//" commentStart="&lt;!">
                <Keywords name="instre1">a b</Keywords><Keywords name="type1"></Keywords>
            </Language></Languages><LexerStyles><LexerType name="mine" ext="More">
            <!-- <WordsStyle styleID="1" fgColor="FFFFFF"/> -->
            <WordsStyle styleID="2" fgColor="0A0B0C" bgColor="" fontStyle="3" />
            </LexerType></LexerStyles></NotepadPlus>"#;
        let names = ["Mine".into(), "Rust".into()];
        add(xml, &names, 0);
        add(xml, &names, 0);
        assert_eq!(count(), LANGS.len() + 1);
        let l = named("Mine").unwrap();
        assert_eq!(
            (l.files, l.line, l.block),
            ("mine md more", "//", ("<!", ""))
        );
        assert_eq!(l.words, [(0, "a b")]);
        let looks = &l.added.as_ref().unwrap().looks;
        assert_eq!(looks.len(), 1);
        let v = &looks[0];
        assert_eq!(
            (v.style, v.ink, v.back, v.font),
            (2, Some(0x0a0b0c), None, 3)
        );
        // It wins over the language that comes with SwiftPad.
        assert_eq!(detect(Some(Path::new("a.MD"))).name, "Mine");
        for broken in [
            "<",
            "<!--",
            "<a b",
            "<Language name=",
            "<Language name='Mine>",
        ] {
            assert!(tags(broken).len() < 2)
        }
        add("<Language name=\"Half", &["Half".into()], 0);
        assert_eq!(named("Half").unwrap().files, "");
    }
    #[test]
    fn extensions_are_unambiguous() {
        let mut seen = std::collections::HashSet::new();
        for key in LANGS.iter().flat_map(|l| l.files.split(' ')) {
            assert!(seen.insert(key), "{key} is listed twice");
        }
    }
}
