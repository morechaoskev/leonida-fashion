class Preview {
	static function number(s:String, other:Int):Int {
		return s == null ? other : Std.parseInt(s);
	}

	public static function start(m:Wardrobe.Main) {
		m.wf_size(number(haxe.macro.Compiler.getDefine("width"), 1920), number(haxe.macro.Compiler.getDefine("height"), 1080));
		m.wf_show(1);
		m.wf_key(haxe.macro.Compiler.getDefine("key") == null ? "F3" : haxe.macro.Compiler.getDefine("key"));
		switch (haxe.macro.Compiler.getDefine("preview")) {
			case "brands": brands(m);
			case "list": list(m);
			case "settings": settings(m);
			case "body": body(m);
			case "photos": photos(m);
			default: home(m);
		}
	}
	static function home(m:Wardrobe.Main) {
		m.wf_view("Head to toe", "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.");
		m.wf_head(0, "Wardrobe", "2 / 17", "", "Type to search everything");
		m.wf_rows("s\tsparkles:6\tWearing now\t5\t0\ns\ttee:0\tTops\t3,029\t1\ns\tcoat:1\tJackets & coats\t412\t0\ns\tjeans:2\tPants, shorts & skirts\t2,244\t1\ns\tdress:3\tDresses & full outfits\t107\t0\ns\tbikini:4\tUnderwear & swimwear\t339\t0\ns\tsneaker:5\tShoes, boots & socks\t1,695\t1\ns\tcap:8\tHats & headwear\t1,940\t0\ns\tgem:7\tJewelry & watches\t1,120\t1\ns\tshades:1\tGlasses & goggles\t1,443\t0\ns\tmasks:3\tMasks & face wraps\t228\t0", 1, 0, 17, 1, 0);
		m.wf_foot("T-shirts, shirts, tank tops, hoodies, sweatshirts, bodices, base layers.", "↑ ↓\tBrowse\t← →\tSection\tEnter\tOpen\tBackspace\tClose\nPgUp PgDn\tPage");
		m.wf_card("", "", "", 0, 0, "", 0, 0);
	}
	static function brands(m:Wardrobe.Main) {
		m.wf_view("Head to toe", "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.");
		m.wf_head(1, "Brands", "1 / 95", "", "Type a brand, like Eris or Nike");
		m.wf_rows("s\t@0\t@0\tlike Nike · 417\t1\ns\t@1\t@1\tlike Adidas · 79\t0\ns\t@2\t@2\t26\t0\ns\t@3\t@3\t53\t0\ns\t@4\t@4\t43\t0\ns\t@5\t@5\tlike Wrangler · 75\t0\ns\t@6\t@6\tlike Versace · 19\t0\ns\t@7\t@7\t34\t1\ns\t@8\t@8\tlike Tommy Hilfiger · 15\t0\ns\t@9\t@9\tlike Supreme · 33\t0\ns\t@10\t@10\tlike Rolex · 14\t0", 0, 0, 95, 2, 0);
		m.wf_foot("Everything Eris makes: sneakers, T-shirts, hoodies, shorts and caps.", "↑ ↓\tBrowse\t← →\tSection\tEnter\tOpen\tBackspace\tClose\nPgUp PgDn\tPage");
		m.wf_card("", "", "", 0, 0, "", 0, 0);
	}
	static function list(m:Wardrobe.Main) {
		m.wf_view("Shoulders and arms", "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.");
		m.wf_head(0, "Wardrobe  \u203A  Tops  \u203A  Hoodies  \u203A  Pullover hoodies", "4 / 111", "", "Type a color, a style or a hash");
		m.wf_rows("a\t@0\tEris Basics Hoodie\t11 colors\t0\na\t@0\tEris Sports Hoodie\t3 colors\t1\na\t@1\tHeat Pullover Hoodie\t5 colors\t0\nv\t@4\tDrip Drops Lips Hoodie\t3 of 5\t0\na\t@9\tBigness Pullover Hoodie\t2 colors\t2\na\t@27\tScorpio Hoodie\t\t0\na\thoodie:0\tPlain Pullover Hoodie\t11 colors\t0\na\thoodie:0\tCropped Hoodie\t11 colors\t0\na\t@19\tHinterland Hoodie\t11 colors\t0\na\t@13\tFerruccio Tucci Hoodie\t2 colors\t0\na\thoodie:0\tBlack pullover hoodie 11\t11 styles\t0", 3, 20, 111, 5, 0);
		m.wf_foot("Hash 0x0E9BF610, Hoodies \u203A Pullover hoodies", "↑ ↓\tBrowse\t← →\tColor\tEnter\tPut it on\tBackspace\tBack");
		m.wf_card("Drip Drops Lips Hoodie", "Hoodies \u203A Pullover\t@4\tkwprb", "Pink", 3, 5, "Goes over your T-shirt and your tank top. Layers well with your necklace.", 1, 1);
	}
	/** The photos are files in `p` beside the page the movie is on. */
	static function photos(m:Wardrobe.Main) {
		m.wf_view("Upper body", "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.");
		m.wf_head(0, "Wardrobe  \u203A  Recently worn", "1 / 30", "", "Type to search everything");
		var rows = [
			"v\t@9\tBigness Long Sleeve Top\tcolor 1 of 4\t0\tp/navy.png", "a\t@9\tBigness Skeleton Racer Jacket\tJackets & coats, 5 colors\t0\tp/lime.png",
			"a\t@9\tBigness Skeleton Racer Jacket\tJackets & coats, 5 colors\t0\tp/white.png", "a\t@4\tAdorn 1979 V-Neck T-Shirt\tTops\t0\tp/adornv.png",
			"a\t@4\tAdorn Los Santos Long Sleeve Top\tTops, 2 colors\t0\tp/adornl.png", "a\tsneaker:0\tLight Cross Trainers\tOn now\t1\tp/cross.png",
			"a\tsneaker:0\tTwo-Strap Velcro Sneakers\tFootwear\t0\tp/two.png", "a\tsneaker:0\tVelcro Strap High Tops\tFootwear, 6 colors\t0\tp/strap.png"];
		m.wf_rows(rows.join("\n"), 0, 0, 30, 5, 1);
		m.wf_foot("Tops \u203A Long-sleeve shirts", "\u2191 \u2193\tBrowse\t\u2190 \u2192\tColor\tEnter\tPut it on\tBackspace\tBack");
		m.wf_card("Bigness Long Sleeve Top", "Tops\t@9\tbkwr\tp/navy.png", "Navy", 1, 4, "Goes over your tank top. Layers well with your necklace.", 1, 1);
	}
	static function body(m:Wardrobe.Main) {
		m.wf_view("Chest", "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.");
		m.wf_head(3, "Skin & body  \u203A  Body shape", "2 / 10", "", "Type to search everything");
		m.wf_rows("v\tperson:0\tReady-made body\tFit\t0\nb\tperson:1\tWeight\t35\t0\nb\tperson:2\tMuscle\t-60\t0\nb\tperson:3\tChest size\t0\t0\nb\tperson:4\tBelly\t100\t0\nb\tperson:5\tHips\t-100\t0\ns\tperson:6\tChest & shoulders\t7\t0\ns\tperson:7\tBelly & waist\t5\t0\na\tperson:8\tBack to my own body\t\t0", 1, 0, 9, 7, 0);
		m.wf_foot("Makes the whole body heavier or lighter.", "\u2191 \u2193\tBrowse\t\u2190 \u2192\tLess or more\tEnter\tBack to 0\tBackspace\tBack");
		m.wf_card("", "", "", 0, 0, "", 0, 0);
	}
	static function settings(m:Wardrobe.Main) {
		m.wf_view("", "");
		m.wf_head(4, "Settings", "2 / 12", "", "");
		m.wf_rows("1\teye:1\tTry on while scrolling\t\t0\nv\tstack:0\tLayering\tSmart\t0\n1\tcamcorder:2\tCamera shows the body part\t\t0\n0\tmovie:3\tSmooth camera\t\t0\n1\tlock:4\tKeep my character\t\t0\nv\tbookmark:5\tBring my clothes back\tAfter loading\t0\na\tsparkles:7\tKeep what I wear now\t\t0\n1\tlabel:1\tOnly what fits my character\t\t0\na\twrench:6\tRepair my look now\t\t0\na\tfloppy:2\tPut everything back\t\t0\na\ttrash:8\tForget what is kept\t\t0", 1, 0, 12, 9, 0);
		m.wf_foot("Hoodies go over T-shirts, and chains, rings, piercings and tattoos add up. Two of the same thing swap.", "↑ ↓\tBrowse\t← →\tSection\tEnter\tChange\tBackspace\tClose\nPgUp PgDn\tPage");
		m.wf_card("Black pullover hoodie with a very long name 11", "Hoodies \u203A Pullover\thoodie:0\t", "Style 7", 7, 24, "The game has no shape of this for your character.", 2, 4);
	}
}
