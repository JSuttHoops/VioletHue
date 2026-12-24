//! Checked splice points against the pinned SDK. All new algorithms live
//! in source modules beside this file. Never write to the external SDK.
use super::hook;

fn between(source: &mut String, start: &str, end: &str, replacement: &str) {
    let a = source
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let b = source[a..]
        .find(end)
        .unwrap_or_else(|| panic!("missing {end}"))
        + a;
    source.replace_range(a..b, replacement);
}
pub fn styles(css: &mut String) {
    hook(css,"pub fn compute(d: &Document, sheet: &Sheet) -> Vec<Style> {",
        "pub fn compute(d:&Document,sheet:&Sheet)->Vec<Style>{compute_styles(d,sheet,None)}
         fn compute_styles(d:&Document,sheet:&Sheet,mut boxes:Option<&mut Vec<Generated>>)->Vec<Style>{
            let mut root_size=BASE;");
    hook(
        css,
        "raw_value: &str, has_var: bool, parent_size: f32, dark: bool) {",
        "raw_value:&str,has_var:bool,parent_size:f32,dark:bool,root_size:f32){",
    );
    *css = css.replace(
        "decl.has_var, parent_size, sheet.dark);",
        "decl.has_var,parent_size,sheet.dark,root_size);",
    );
    hook(
        css,
        "let value = resolved.trim();",
        "let adjusted=root_units(resolved.trim(),root_size);let value=adjusted.as_ref();",
    );
    // Class names in utility styles often contain escaped punctuation.
    between(
        css,
        "let ident = |i: &mut usize| {",
        "    while i < chars.len() {\n        match chars[i] {",
        "let ident=|i:&mut usize|css_identifier(&chars,i);\n",
    );
    hook(
        css,
        "let ch = chars[i];\n        if let Some(q) = quote {\n            cur.push(ch);",
        r"let ch = chars[i];
        if ch=='\\' && i+1<chars.len(){cur.extend([ch,chars[i+1]]);i+=2;continue;}
        if let Some(q) = quote {
            cur.push(ch);",
    );
    hook(
        css,
        r#""line-height" => apply_line_height(s, first),"#,
        r#""line-height" => apply_line_height(s, value),"#,
    );
    hook(
        css,
        "enum Pseudo {",
        "enum Pseudo { Any(Vec<Compound>,bool),",
    );
    between(
        css,
        "// Support single simple selector inside :is()/:where().",
        "                        }\n                        _ => return None,",
        "let mut choices=Vec::new();
         for part in split_top_level(&arg,',').into_iter().take(32){
             if let Some(inner)=parse_compound(part.trim(),false){choices.push(inner);}
         }
         if choices.is_empty(){return None;}
         c.pseudos.push(Pseudo::Any(choices,pseudo==\"where\"));\n",
    );
    hook(
        css,
        "Pseudo::Not(inner) => !matches_compound(d, node, inner),",
        "Pseudo::Any(list,_)=>list.iter().any(|c|matches_compound(d,node,c)),
         Pseudo::Not(inner) => !matches_compound(d, node, inner),",
    );
    between(
        css,
        "let specificity: u32 = parts",
        "parts.reverse();",
        "let specificity:u32=parts.iter().map(weight).sum();\n",
    );
    hook(
        css,
        "pub struct Style {",
        "pub struct Style { pub(crate) extra: Option<Box<Extra>>, casing:Casing,",
    );
    hook(
        css,
        "vars: None,",
        "extra:None, casing:Casing::Normal, vars: None,",
    );
    hook(
        css,
        "vars: self.vars.clone(),",
        "extra:None, casing:self.casing, vars: self.vars.clone(),",
    );
    hook(css, "struct Rule {", "struct Rule { pseudo: Option<usize>,");
    hook(
        css,
        "if let Some(selector) = parse_selector(sel_str) {",
        "let (base,pseudo)=pseudo_selector(sel_str);
        if let Some(selector)=parse_selector(base) {
            if presence.is_some_and(|p| !p.possible(&selector)){continue;}",
    );
    hook(
        css,
        "Rule { selector, decl_block:",
        "Rule { pseudo, selector, decl_block:",
    );
    hook(
        css,
        "dark: bool, depth: usize) {",
        "dark: bool, depth: usize, presence:Option<&Presence>) {",
    );
    *css = css.replace(
        "parse_sheet_inner(body, rules, decl_blocks, dark, depth + 1);",
        "parse_sheet_inner(body, rules, decl_blocks, dark, depth + 1,presence);",
    );
    hook(
        css,
        "parse_sheet_inner(&clean, rules, decl_blocks, dark, 0);",
        "parse_sheet_inner(&clean, rules, decl_blocks, dark, 0,None);",
    );
    hook(
        css,
        "let mut sheet = Sheet {",
        "Self::indexed(rules,decl_blocks,dark) }
        fn indexed(rules:Vec<Rule>,decl_blocks:Vec<Vec<Decl>>,dark:bool)->Sheet {
        let mut sheet = Sheet {",
    );
    hook(
        css,
        "let inline = d.attribute(node, \"style\").map(parse_declarations);",
        "let pseudo=take_pseudo(&mut matched);
        let inline = d.attribute(node, \"style\").map(parse_declarations);",
    );
    hook(
        css,
        "next_bloom |= node_bloom(d, node);",
        "if name==\"html\" && parent_idx==0 {root_size=s.font_size;}
        if !pseudo.is_empty() && s.display!=Display::None && let Some(out)=boxes.as_deref_mut(){
            generate(d,node,&s,&pseudo,sheet,root_size,out);
        }
        if s.out_of_flow && s.display==Display::Inline {s.display=Display::Block;}
        next_bloom |= node_bloom(d, node);",
    );
    // Resolve variables after collecting the entire declaration block.
    between(
        css,
        "let val = if decl.has_var {",
        "map.insert(decl.property.clone(), val);",
        "let val=decl.value.clone(); ",
    );
    between(css, "fn resolve_vars<'a>", "fn split_first_top_level", "");
    hook(
        css,
        "match property {\n        \"display\" => {",
        "let property=physical_property(property);
        if mobile_declaration(s,property,value,em) {return;}
        match property {\n        \"display\" => {",
    );
    *css = css.replace("parse_dim(first, em)", "parse_dim(value, em)");
    hook(
        css,
        "let tokens: Vec<&str> = value.split_whitespace().collect();\n            let parse_m",
        "let tokens=components(value); let parse_m",
    );
    hook(
        css,
        "let parts: Vec<f32> = value\n                .split_whitespace()",
        "let parts:Vec<f32>=components(value).into_iter()",
    );
    hook(
        css,
        "let mut it = value.split_whitespace();\n            if let Some(a) = it.next()",
        "let mut it=components(value).into_iter(); if let Some(a) = it.next()",
    );
    hook(
        css,
        "let Some(px) = length(first, em, VIEWPORT_CSS_WIDTH * SCALE) else",
        "let Some(px) = length(value, em, VIEWPORT_CSS_WIDTH * SCALE) else",
    );
    hook(
        css,
        "(length(p, em, VIEWPORT_CSS_WIDTH * SCALE).unwrap_or(0.0).clamp(0.0, 160.0 * SCALE), false)",
        "(length(p, em, VIEWPORT_CSS_WIDTH * SCALE).unwrap_or(0.0).clamp(-80.0 * SCALE, 160.0 * SCALE), false)",
    );
    hook(
        css,
        "let px = px.clamp(0.0, 160.0 * SCALE);\n            match property",
        "let px=px.clamp(if property.starts_with(\"margin\"){ -80.*SCALE }else{ 0. },160.*SCALE); match property",
    );
}
pub fn layout(src: &mut String) {
    // Emit a marker only when a line, widget or image survived layout.
    hook(
        src,
        "if s.display == Display::ListItem && s.bullets && !s.visibility_hidden {\n            self.marker(node, &s, inner_x, y);\n        }",
        "let first_item=self.out.items.len();let marker_y=y; let first_pin=self.out.pinned.len();",
    );
    hook(src,"y += s.padding_bottom.round() as i32 + bb;",
       "if s.display==Display::ListItem && s.bullets && !s.visibility_hidden && y>marker_y {
            let baseline=self.out.items[first_item..].iter().enumerate().find_map(|(k,item)| match item {
                Item::Text{baseline,text,..} if !text.trim().is_empty()=>Some(*baseline-face(self.fonts,&s).ascent()),
                Item::Fill{r,..} if self.out.image_items.contains_key(&(k+first_item)) || self.out.form_items.contains_key(&(k+first_item)) => Some(r.y0),
                _=>None,
            });
            if let Some(my)=baseline {self.marker(node,&s,inner_x,my.max(marker_y));}
        }
        if matches!(s.height,Dim::Auto) && let Some(ratio)=s.extra.as_ref().and_then(|e|e.ratio){
            y=y.max(top+((inner_w as f32 /ratio).round() as i32).clamp(0,1368));
        }
        y += s.padding_bottom.round() as i32 + bb;");
    hook(
        src,
        "self.margin = s.margin_bottom.round() as i32;\n        y + self.margin",
        "for pin in &mut self.out.pinned[first_pin..] {
            if pin.sticky && pin.limit.is_none(){pin.limit=Some((y-pin.height).max(pin.origin));}
        }
        self.margin = s.margin_bottom.round() as i32;\n        y + self.margin",
    );
    hook(
        src,
        "pub struct ImageSlot {",
        "pub struct ImageSlot { pub cover:bool,pub mask:Option<u32>,",
    );
    hook(
        src,
        "self.out.images.push(ImageSlot {",
        "self.out.images.push(ImageSlot {mask:self.styles[node].mask_color(),cover:self.styles[node].extra.as_ref().is_some_and(|e|e.cover),",
    );
    hook(
        src,
        "blit_slice(c, iw, ih, px, shifted);",
        "if let Some(color)=slot.mask {paint_mask(c,iw,ih,px,shifted,color);}else if slot.cover{paint_cover(c,iw,ih,px,shifted);}else{blit_slice(c, iw, ih, px, shifted);}",
    );
    hook(
        src,
        "c.round_rect(shifted, 6.0, *color);",
        "if slot.mask.is_some(){continue;} c.round_rect(shifted, 6.0, *color);",
    );
    hook(
        src,
        "let mut y = y - self.margin + self.margin.max(top_margin);",
        "let mut y=y-self.margin+collapse(self.margin,top_margin);",
    );
    position_hooks(src);
}

fn position_hooks(src: &mut String) {
    hook(
        src,
        "pub struct Layout {",
        "pub struct Layout { pinned:Vec<Pin>, menu_items:Vec<(usize,u8)>,",
    );
    hook(
        src,
        "struct Builder<'a> {",
        "struct Builder<'a> { anchors:Vec<&'a str>,container:Option<Rect>, assigned:Option<usize>,",
    );
    hook(
        src,
        "let mut b = Builder {",
        "let mut b = Builder { anchors:Vec::new(),container:None,assigned:None,",
    );
    *src = src.replace(
        "image_items: HashMap::new(),",
        "pinned:Vec::new(),menu_items:Vec::new(),image_items: HashMap::new(),",
    );
    hook(src, "fn block(&mut self,", "fn normal_block(&mut self,");
    hook(
        src,
        "let s = s.clone();\n        let link = self.link_of(node, link);",
        "let mut s=s.clone();if self.assigned==Some(node){s.width=Dim::Auto;s.min_width=Dim::Auto;}let link=self.link_of(node,link);",
    );
    hook(
        src,
        "} else if s.is_flex() {\n            y = self.flex(",
        "} else if let Some(bottom)=self.tracks(node,&s,inner_x,inner_w,y,link,depth+1){y=bottom;
          } else if s.is_flex(){y=self.flex(",
    );
    hook(
        src,
        "for (idx, item) in l.items.iter().enumerate() {",
        "for idx in l.paint_order() { let item=&l.items[idx];",
    );
    hook(
        src,
        "self.out.anchors.entry(a.to_string()).or_insert(y);",
        "if let std::collections::hash_map::Entry::Vacant(e)=self.out.anchors.entry(a.to_string()){e.insert(y);self.anchors.push(a);}",
    );
    hook(
        src,
        "b.out.height = y;",
        "b.out.height = y; b.out.place_pinned(0,1368);",
    );
    hook(
        src,
        "let min_y = top + (h.round() as i32).min((crate::style::VIEWPORT_CSS_HEIGHT * SCALE) as i32);",
        "let h=if let Dim::Px(max)=s.max_height {h.min(max)}else{h};
         let min_y=top+(h.round() as i32).clamp(0,1368);",
    );
}
