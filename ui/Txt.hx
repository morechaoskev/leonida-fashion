import flash.display.Sprite;
import flash.text.Font;
import flash.text.TextField;
import flash.text.TextFormat;
import flash.text.TextFormatAlign;

@:font("Title.ttf", " -~ …")
class TitleFont extends Font {}

@:font("Text.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class TextFont extends Font {}

@:font("Bold.ttf", " -~ -ſ–-—‘-„•…‹-›Ơ-ưȘ-ț΄-ώЀ-џҐ-ґẠ-ỹ←-↓")
class BoldFont extends Font {}

@:font("Icons.ttf", "a-z")
class IconFont extends Font {}

/** Text. */
class Txt {
	/** The size brands' names are written in. */
	public static inline var LOGO = 30;

	static var title:String;
	static var medium:String;
	static var bold:String;
	static var icons:String;
	static var brands:String;

	public static function register() {
		Font.registerFont(TitleFont);
		Font.registerFont(TextFont);
		Font.registerFont(BoldFont);
		Font.registerFont(IconFont);
		Font.registerFont(BrandData.BrandFont);
		title = new TitleFont().fontName;
		medium = new TextFont().fontName;
		bold = new BoldFont().fontName;
		icons = new IconFont().fontName;
		brands = new BrandData.BrandFont().fontName;
	}

	static function make(parent:Sprite, font:String, size:Float, align:TextFormatAlign):TextField {
		var t = new TextField();
		t.embedFonts = true;
		t.selectable = false;
		t.defaultTextFormat = new TextFormat(font, size, Paint.TEXT, null, null, null, null, null, align);
		t.height = size * 1.7;
		parent.addChild(t);
		return t;
	}

	/** Wide letters for what is always there: Latin only. */
	public static function caps(p:Sprite, size:Int, align:TextFormatAlign):TextField {
		return make(p, title, size, align);
	}

	public static function text(p:Sprite, size:Int, align:TextFormatAlign):TextField {
		return make(p, medium, size, align);
	}

	public static function strong(p:Sprite, size:Int, align:TextFormatAlign):TextField {
		return make(p, bold, size, align);
	}

	public static function icon(p:Sprite, size:Int):TextField {
		return make(p, icons, size, TextFormatAlign.CENTER);
	}

	/** How a brand writes itself; see `Brand.write`. */
	public static function logo(p:Sprite):TextField {
		return make(p, brands, LOGO, TextFormatAlign.LEFT);
	}

	/** Text that goes on for several lines. */
	public static function lines(p:Sprite, size:Int, height:Float):TextField {
		var t = make(p, medium, size, TextFormatAlign.LEFT);
		t.multiline = true;
		t.wordWrap = true;
		t.height = height;
		return t;
	}

	public static function put(t:TextField, x:Float, y:Float, w:Float, s:String, color:Int) {
		t.x = x;
		t.y = y;
		t.width = w;
		t.text = s == null ? "" : s;
		t.textColor = color;
		t.visible = true;
	}

	/** The same, with "…" at the end of what is too long for one line. */
	public static function fit(t:TextField, x:Float, y:Float, w:Float, s:String, color:Int) {
		put(t, x, y, w, s, color);
		if (s == null || t.textWidth <= w - 5) return;
		var n = Std.int(s.length * (w - 5) / t.textWidth) + 2;
		do {
			n--;
			t.text = StringTools.rtrim(s.substr(0, n)) + "\u2026";
		} while (n > 3 && t.textWidth > w - 5);
	}
}
