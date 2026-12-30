use crate::api::encode;
use serde_json::Value as V;
pub fn field<'a>(v: &'a V, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn name(v: &V) -> &str {
    ["title", "name", "value"]
        .iter()
        .map(|k| field(v, k))
        .find(|x| !x.is_empty())
        .unwrap_or("—")
}
pub fn songs(v: &V) -> Vec<V> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn albums(kind: &str, page: usize) -> String {
    format!("getAlbumList2?type={kind}&size=30&offset={}", page * 30)
}
pub fn search(q: &str, page: usize) -> String {
    format!(
        "search3?query={}&songCount=50&songOffset={}&albumCount=10&artistCount=10",
        encode(q),
        page * 50
    )
}
pub fn groups(v: &V) -> Vec<(&'static str, Vec<V>)> {
    let mut out = vec![];
    let mut artists = vec![];
    for i in songs(&v["artists"]["index"]) {
        artists.extend(songs(&i["artist"]))
    }
    if !artists.is_empty() {
        out.push(("Артисты", artists))
    }
    for (root, key, title) in [
        ("genres", "genre", "Жанры"),
        ("playlists", "playlist", "Плейлисты"),
        ("searchResult3", "artist", "Артисты"),
        ("starred2", "artist", "Артисты"),
        ("albumList2", "album", "Альбомы"),
        ("artist", "album", "Альбомы"),
        ("searchResult3", "album", "Альбомы"),
        ("starred2", "album", "Альбомы"),
        ("album", "song", "Треки"),
        ("playlist", "entry", "Треки"),
        ("searchResult3", "song", "Треки"),
        ("starred2", "song", "Треки"),
        ("randomSongs", "song", "Треки"),
        ("songsByGenre", "song", "Треки"),
        ("nowPlaying", "entry", "Треки"),
        ("similarSongs2", "song", "Треки"),
    ] {
        let items = songs(&v[root][key]);
        if !items.is_empty() {
            out.push((title, items))
        }
    }
    out
}
#[test]
fn routes() {
    assert!(search("a & b", 1).contains("a+%26+b&songCount=50&songOffset=50"));
    assert_eq!(
        groups(&serde_json::json!({"artists":{"index":[{"artist":[{"name":"A"}]}]}}))[0]
            .1
            .len(),
        1
    );
}
