//! Тесты против живого API. Помечены `#[ignore]`: зависят от сети, в обычном `cargo test` не гоняются.
//!
//! Запуск: `cargo test -p anix-api --test live -- --ignored --nocapture`
//!
//! Их задача — поймать расхождение моделей с реальными ответами. Юнит-тесты в крейте
//! проверяют разбор на зафиксированных строках и такого расхождения не увидят.

use anix_api::{Client, Release, SearchBy};

/// «Сильнейший герой, обученный в тайном подземелье!» — 12 серий, есть Kodik.
const RELEASE_ID: i64 = 17052;

#[tokio::test]
#[ignore = "требует сети"]
async fn resolves_full_chain_anonymously() {
    // Токена нет: цепочка до ссылки на видеохост работает без авторизации.
    let client = Client::new().unwrap();

    let release = client
        .release(RELEASE_ID)
        .await
        .expect("запрос релиза")
        .expect("релиз существует");
    assert_eq!(release.id, RELEASE_ID);
    assert!(!release.display_title().is_empty());
    assert!(release.grade > 0.0, "оценка не разобралась: {release:?}");

    let voiceovers = client.voiceovers(RELEASE_ID).await.expect("озвучки");
    assert!(!voiceovers.is_empty());

    let voiceover = voiceovers.first().unwrap();
    let sources = client
        .sources(RELEASE_ID, voiceover.id)
        .await
        .expect("источники");
    // Регрессия: со второго источника озвучка приезжает обратной ссылкой Jackson,
    // и без её раскрытия ответ либо не разбирался, либо терял данные.
    assert!(
        sources.len() > 1,
        "нужно минимум два источника, иначе проверка обратных ссылок бессмысленна"
    );
    for source in &sources {
        let voiceover = source
            .voiceover
            .as_ref()
            .unwrap_or_else(|| panic!("у источника {} нет озвучки", source.name));
        assert!(
            voiceover.get().is_some(),
            "обратная ссылка не раскрыта у источника {}: {:?}",
            source.name,
            voiceover.backref()
        );
    }

    let kodik = sources
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("kodik"))
        .unwrap_or_else(|| panic!("нет источника Kodik среди {sources:?}"));

    let episodes = client
        .episodes(RELEASE_ID, voiceover.id, kodik.id)
        .await
        .expect("серии");
    assert!(!episodes.is_empty());

    let first = &episodes[0];
    assert_eq!(first.position, 1);
    let url = first.url.as_deref().expect("у серии есть ссылка");
    assert!(
        url.contains("kodik"),
        "ожидалась ссылка на kodik, получено {url}"
    );
    eprintln!(
        "{} — {} серий, первая: {url}",
        release.display_title(),
        episodes.len()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn missing_release_is_none_not_error() {
    let client = Client::new().unwrap();
    assert!(client.release(999_999_999).await.unwrap().is_none());
}

#[tokio::test]
#[ignore = "требует сети"]
async fn random_release_deserializes() {
    // Случайный релиз — дешёвая проверка модели на произвольных данных:
    // у разных тайтлов по-разному заполнены необязательные поля.
    let client = Client::new().unwrap();
    for _ in 0..5 {
        let release = client.random_release().await.expect("случайный релиз");
        assert!(release.is_some());
    }
}

#[tokio::test]
#[ignore = "требует сети"]
async fn mirrors_are_reachable() {
    let mirrors = anix_api::mirrors::fetch().await.expect("список зеркал");
    assert!(mirrors.contains_key("default"), "получено: {mirrors:?}");
}

#[tokio::test]
#[ignore = "требует сети"]
async fn sign_in_with_bogus_credentials_is_rejected_cleanly() {
    // Проверяем путь отказа: он не требует настоящих учётных данных, но
    // подтверждает, что код из тела превращается в доменную ошибку, а не в панику.
    let client = Client::new().unwrap();
    let err = client
        .sign_in("", "")
        .await
        .expect_err("пустые данные не должны пускать");

    assert!(
        matches!(
            err,
            anix_api::SignInError::InvalidLogin | anix_api::SignInError::InvalidPassword
        ),
        "ожидался отказ по логину или паролю, получено: {err}"
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn search_returns_a_page_of_releases() {
    let client = Client::new().unwrap();
    let page = client
        .search_releases("наруто", SearchBy::Title, 0)
        .await
        .expect("поиск");

    assert!(!page.content.is_empty(), "выдача пуста");
    assert!(page.total_count > 0);
    assert!(
        page.content
            .iter()
            .any(|r| r.display_title().to_lowercase().contains("наруто")),
        "в выдаче нет ничего похожего: {:?}",
        page.content
            .iter()
            .map(|r| r.display_title())
            .collect::<Vec<_>>()
    );
    eprintln!(
        "найдено {} за {} страниц, первая: {}",
        page.total_count,
        page.total_page_count,
        page.content[0].display_title()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn filter_returns_ongoing_releases() {
    use anix_api::{ReleaseFilter, ReleaseStatus};

    let client = Client::new().unwrap();
    let filter = ReleaseFilter {
        status: Some(ReleaseStatus::Airing),
        ..Default::default()
    };
    let page = client.filter_releases(&filter, 0).await.expect("фильтр");

    assert!(!page.content.is_empty(), "онгоингов не бывает ноль");
    // Отбор должен работать: status в ответе — тот, что просили.
    let mismatched: Vec<_> = page
        .content
        .iter()
        .filter(|r| r.status.as_ref().is_some_and(|s| s.id != 2))
        .map(|r| r.display_title())
        .collect();
    assert!(
        mismatched.is_empty(),
        "не онгоинги в выдаче: {mismatched:?}"
    );
    eprintln!(
        "онгоингов: {}, первый: {}",
        page.total_count,
        page.content[0].display_title()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn public_profile_lists_are_readable_without_token() {
    use anix_api::BookmarkList;

    // Профиль взят из комментариев к релизу — публичный.
    const PROFILE: i64 = 1_712_229;

    let client = Client::new().unwrap();
    let mut found = 0;
    for list in BookmarkList::all() {
        let page = client
            .profile_bookmarks(PROFILE, list, 0, anix_api::BookmarkSort::AddedNew)
            .await
            .unwrap_or_else(|err| panic!("список {list:?}: {err}"));
        found += page.total_count;
    }
    assert!(found > 0, "у профиля пустые списки — тест бессмысленен");
    eprintln!("всего в списках профиля: {found}");
}

#[tokio::test]
#[ignore = "требует сети"]
async fn own_lists_without_token_report_unauthorized() {
    use anix_api::BookmarkList;

    // Токена нет: API должен ответить кодом 401 в теле, а не сетевой ошибкой.
    let client = Client::new().unwrap();
    let err = client
        .bookmarks(
            BookmarkList::Watching,
            0,
            anix_api::BookmarkSort::AddedNew,
            anix_api::AnnounceFilter::Show,
        )
        .await
        .expect_err("без токена свой список отдавать нельзя");

    assert!(
        err.is_unauthorized(),
        "ожидался отказ по токену, получено: {err}"
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn release_carries_the_facts_the_screen_shows() {
    // «Наруто»: заполнено почти всё, кроме заметки и расписания.
    let client = Client::new().unwrap();
    let release = client
        .release(609)
        .await
        .expect("запрос")
        .expect("релиз существует");

    assert_eq!(release.age_rating.as_deref(), Some("16+"));
    assert_eq!(release.season.as_deref(), Some("Осень"));
    assert!(release.author.is_some(), "нет автора первоисточника");
    assert!(release.director.is_some(), "нет режиссёра");
    assert_eq!(release.source.as_deref(), Some("манга"));
    assert!(release.favorites_count > 0, "нет счётчика избранного");
    assert!(release.comment_count > 0, "нет счётчика комментариев");
    assert!(release.collection_count > 0, "нет счётчика коллекций");
    assert!(release.release_date.is_some(), "нет периода показа");
    eprintln!(
        "{}: {} · {} · {} в избранном",
        release.display_title(),
        release.age_rating.as_deref().unwrap_or("—"),
        release.source.as_deref().unwrap_or("—"),
        release.favorites_count
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn airing_release_tells_the_day_and_the_last_episode() {
    // Расписание — единственный надёжный способ достать выходящий релиз:
    // конкретный тайтл однажды закончится, а день недели всегда непуст.
    let client = Client::new().unwrap();
    let schedule = client.schedule().await.expect("расписание");
    let (_, today) = schedule
        .days()
        .into_iter()
        .find(|(_, releases)| !releases.is_empty())
        .expect("в расписании не бывает пустой недели");

    let release = client
        .release(today[0].id)
        .await
        .expect("запрос")
        .expect("релиз существует");

    assert!(
        release.broadcast.is_some(),
        "у выходящего релиза {} нет дня выхода",
        release.display_title()
    );
    let update = release
        .episode_last_update
        .as_ref()
        .expect("у выходящего релиза есть последняя серия");
    assert!(update.last_episode_update_date > 0);
    eprintln!(
        "{}: {} — {} ({})",
        release.display_title(),
        release.broadcast.as_deref().unwrap_or("—"),
        update.last_episode_update_name.as_deref().unwrap_or("—"),
        update
            .last_episode_type_update_name
            .as_deref()
            .unwrap_or("—")
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn franchise_list_is_keyed_by_the_franchise_not_the_release() {
    // «Наруто» (609) входит во франшизу 267 из 27 релизов. Номер 609 как
    // идентификатор франшизы тоже существует — и отдаёт совсем другое.
    let client = Client::new().unwrap();
    let release = client
        .release(609)
        .await
        .expect("запрос")
        .expect("релиз существует");

    let franchise = release.related.as_ref().expect("франшиза");
    assert!(franchise.is_real());
    assert!(
        release.related_count > 3,
        "во франшизе «Наруто» много релизов"
    );
    assert_eq!(
        release.related_releases.len(),
        3,
        "в самом релизе приезжает превью из трёх"
    );

    let page = client.related(franchise.id, 0).await.expect("франшиза");
    assert!(page.content.len() > 3, "полный список длиннее превью");
    assert_eq!(
        page.has_more,
        (page.content.len() as i64) < page.total_count
    );
    assert!(
        page.content.iter().any(|item| item.id == release.id),
        "сам релиз обязан быть во франшизе"
    );
    // Без `API-Version: v2` описания приезжают пустыми — карточка связанного
    // показывает три строки описания, и проверять это надо здесь.
    assert!(
        page.content.iter().any(|item| item
            .description
            .as_deref()
            .is_some_and(|text| !text.is_empty())),
        "описания пусты — потерялся заголовок API-Version"
    );
    eprintln!(
        "{}: франшиза {} — {} релизов",
        release.display_title(),
        franchise.name_ru.as_deref().unwrap_or("—"),
        page.total_count
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn recommendations_come_with_the_release() {
    // Блок «Рекомендуем также» — поле ответа, а не отдельный запрос.
    // Тест сторожит именно это: появится эндпоинт — поле опустеет, и мы
    // узнаем об этом здесь, а не по пустой полке на экране.
    let client = Client::new().unwrap();
    let release = client
        .release(609)
        .await
        .expect("запрос")
        .expect("релиз существует");

    assert!(
        !release.recommended_releases.is_empty(),
        "у «Наруто» рекомендации быть обязаны"
    );
    let resolved = release
        .recommended_releases
        .iter()
        .filter_map(|item| item.get())
        .count();
    assert_eq!(
        resolved,
        release.recommended_releases.len(),
        "часть рекомендаций приехала обратными ссылками — раскрывать их некому"
    );
    eprintln!(
        "{}: {} рекомендаций, первая — {}",
        release.display_title(),
        release.recommended_releases.len(),
        release.recommended_releases[0]
            .get()
            .map(Release::display_title)
            .unwrap_or_default()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn release_collections_are_two_different_lists_not_two_orders() {
    use anix_api::ReleaseCollectionSort;

    // «Наруто» лежит в тысячах коллекций, и `sort` здесь меняет не порядок,
    // а саму выборку: «недавние» короче «популярных» на порядок.
    let client = Client::new().unwrap();
    let popular = client
        .release_collections(609, 0, ReleaseCollectionSort::Popular)
        .await
        .expect("популярные");
    let recent = client
        .release_collections(609, 0, ReleaseCollectionSort::Recent)
        .await
        .expect("недавние");

    assert!(!popular.content.is_empty());
    assert!(!recent.content.is_empty());
    assert!(
        popular.total_count > recent.total_count,
        "популярных {} против недавних {} — ожидалось больше",
        popular.total_count,
        recent.total_count
    );
    // У коллекций пагинация честная, в отличие от каталога.
    assert!(popular.total_page_count > 0, "итоги коллекций заполнены");
    eprintln!(
        "коллекций с «Наруто»: {} популярных, {} недавних",
        popular.total_count, recent.total_count
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn comments_read_in_three_orders_and_keep_their_release() {
    use anix_api::CommentSort;

    let client = Client::new().unwrap();
    let newest = client
        .release_comments(609, 0, CommentSort::Newest)
        .await
        .expect("новые");
    let oldest = client
        .release_comments(609, 0, CommentSort::Oldest)
        .await
        .expect("старые");
    let popular = client
        .release_comments(609, 0, CommentSort::Popular)
        .await
        .expect("популярные");

    assert!(!newest.content.is_empty());
    // Порядок обязан различаться, иначе `sort` игнорируется сервером.
    assert_ne!(newest.content[0].id, oldest.content[0].id);
    assert!(
        newest.content[0].timestamp > oldest.content[0].timestamp,
        "«сначала новые» и «сначала старые» перепутаны местами"
    );
    assert!(
        popular.content[0].vote_count > newest.content[0].vote_count,
        "«популярные» не подняли наверх самый заметный комментарий"
    );

    // Релиз схлопывается в обратную ссылку со второй записи — без раскрытия
    // «комментарии недели» остались бы без карточек.
    for comment in &newest.content {
        assert!(
            comment
                .release
                .as_ref()
                .is_some_and(|release| release.get().is_some()),
            "обратная ссылка не раскрыта у комментария {}",
            comment.id
        );
    }

    // Итоги у комментариев честные, в отличие от каталога.
    assert!(newest.total_page_count > 1);
    assert!(newest.has_more);

    let parent = newest
        .content
        .iter()
        .find(|comment| comment.reply_count > 0)
        .or_else(|| popular.content.iter().find(|c| c.reply_count > 0));
    if let Some(parent) = parent {
        let replies = client
            .comment_replies(parent.id, 0, CommentSort::Newest)
            .await
            .expect("ответы");
        assert!(!replies.content.is_empty(), "ответы обещаны, но не пришли");
        assert!(replies.content.iter().all(|reply| reply.is_reply));
        eprintln!("ответов у {}: {}", parent.id, replies.total_count);
    }

    eprintln!(
        "комментариев к «Наруто»: {} за {} страниц",
        newest.total_count, newest.total_page_count
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn collection_comments_have_no_release() {
    use anix_api::CommentSort;

    // Коллекция 510 — самая обсуждаемая в выдаче, 355 комментариев.
    let client = Client::new().unwrap();
    let page = client
        .collection_comments(510, 0, CommentSort::Popular)
        .await
        .expect("комментарии коллекции");

    assert!(!page.content.is_empty());
    assert!(
        page.content.iter().all(|comment| comment.release.is_none()),
        "у комментария коллекции релиза быть не должно"
    );
    assert!(
        page.content.iter().any(|comment| comment.profile.is_some()),
        "автор обязан приезжать"
    );
    eprintln!("комментариев к коллекции 510: {}", page.total_count);
}

#[tokio::test]
#[ignore = "требует сети"]
async fn week_of_the_discover_screen_is_readable_anonymously() {
    let client = Client::new().unwrap();

    let comments = client.comments_week().await.expect("комментарии недели");
    assert!(!comments.is_empty(), "полка недели не бывает пустой");
    for comment in &comments {
        assert!(
            comment
                .release
                .as_ref()
                .is_some_and(|release| release.get().is_some()),
            "комментарий {} остался без релиза: обратная ссылка не раскрыта",
            comment.id
        );
    }

    let week = client.collections_week(0).await.expect("коллекции недели");
    assert!(!week.is_empty(), "подборка недели не бывает пустой");

    // Та же выдача, но через общий список: `sort=4` — это не порядок, а
    // отбор, и он заметно короче полного каталога коллекций.
    use anix_api::CollectionSort;
    let all = client
        .collections(0, CollectionSort::Leaders)
        .await
        .expect("все коллекции");
    let popular_week = client
        .collections(0, CollectionSort::PopularWeek)
        .await
        .expect("популярные за неделю");
    assert!(
        all.total_count > popular_week.total_count * 10,
        "«за неделю» {} против всех {} — ожидалась заметно меньшая выборка",
        popular_week.total_count,
        all.total_count
    );

    eprintln!(
        "комментариев недели {}, коллекций недели {}, за неделю всего {}",
        comments.len(),
        week.len(),
        popular_week.total_count
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn recommendations_need_a_token() {
    // Анонимно эндпоинт отвечает 401 — и это должно приезжать доменной
    // ошибкой «нужен вход», а не падением разбора.
    let client = Client::new().unwrap();
    let err = client
        .recommendations(0)
        .await
        .expect_err("без токена рекомендаций нет");
    assert!(
        err.is_unauthorized(),
        "ожидался отказ по токену, получено: {err}"
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn someone_elses_profile_is_readable_without_a_token() {
    // Профиль взят из комментариев к «Наруто» — открытый и живой.
    const PROFILE: i64 = 887_339;

    let client = Client::new().unwrap();
    let view = client.profile(PROFILE).await.expect("профиль");
    let profile = view.profile.expect("профиль существует");
    assert!(!view.is_mine, "анонимный запрос не может быть «своим»");

    assert!(profile.register_date > 0, "нет даты регистрации");
    assert!(profile.last_activity_time > 0, "нет последней активности");
    assert!(!profile.preferred_genres.is_empty(), "нет любимых жанров");
    assert!(!profile.watch_dynamics.is_empty(), "нет динамики просмотра");
    assert!(!profile.friends_preview.is_empty(), "нет друзей превью");
    assert_eq!(
        profile.friends_preview.len().min(3),
        profile.friends_preview.len(),
        "превью друзей длиннее трёх — значит это уже полный список"
    );

    let friends = client
        .profile_friends(PROFILE, 0)
        .await
        .expect("список друзей");
    assert!(!friends.content.is_empty());
    assert!(
        friends.content.len() as i64 >= profile.friends_preview.len() as i64,
        "полный список короче превью"
    );

    eprintln!(
        "{}: {} друзей, любимый жанр — {} ({}%)",
        profile.login,
        profile.friend_count,
        profile.preferred_genres[0].name,
        profile.preferred_genres[0].percentage
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn release_votes_sort_by_stars_is_a_filter_in_disguise() {
    use anix_api::VoteSort;

    const PROFILE: i64 = 887_339;
    let client = Client::new().unwrap();

    let newest = client
        .profile_release_votes(PROFILE, 0, VoteSort::Newest)
        .await
        .expect("оценки");
    assert!(!newest.content.is_empty());
    for release in &newest.content {
        assert!(
            release.own_vote().is_some(),
            "в разделе оценок у релиза {} нет оценки",
            release.display_title()
        );
        assert!(release.voted_at > 0, "нет даты оценки");
    }

    let oldest = client
        .profile_release_votes(PROFILE, 0, VoteSort::Oldest)
        .await
        .expect("оценки");
    assert!(
        newest.content[0].voted_at > oldest.content[0].voted_at,
        "«сначала последние» и «сначала старые» перепутаны"
    );

    // Три звезды — это не порядок, а отбор: в выдаче остаются только тройки.
    let threes = client
        .profile_release_votes(PROFILE, 0, VoteSort::ThreeStars)
        .await
        .expect("тройки");
    assert!(
        threes.content.iter().all(|r| r.own_vote() == Some(3)),
        "в «трёх звёздах» оказалось что-то другое"
    );
    eprintln!(
        "оценок на странице {}, троек {}",
        newest.content.len(),
        threes.content.len()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn lists_do_sort_by_rating_after_all() {
    use anix_api::{BookmarkList, BookmarkSort};

    // Раньше в `docs/UX.md` было записано, что сортировки по рейтингу у
    // списков нет. Есть: коды 7 и 8. Профиль открытый, список из трёх сотен.
    const PROFILE: i64 = 887_339;

    let client = Client::new().unwrap();
    let high = client
        .profile_bookmarks(
            PROFILE,
            BookmarkList::Completed,
            0,
            BookmarkSort::RatingHigh,
        )
        .await
        .expect("по убыванию оценки");
    let low = client
        .profile_bookmarks(PROFILE, BookmarkList::Completed, 0, BookmarkSort::RatingLow)
        .await
        .expect("по возрастанию оценки");

    assert!(!high.content.is_empty() && !low.content.is_empty());
    assert!(
        high.content[0].grade > low.content[0].grade,
        "порядок по рейтингу не сработал: {} против {}",
        high.content[0].grade,
        low.content[0].grade
    );
    eprintln!(
        "лучший {:.2} ({}), худший {:.2} ({})",
        high.content[0].grade,
        high.content[0].display_title(),
        low.content[0].grade,
        low.content[0].display_title()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn random_from_a_list_and_a_collection_works_anonymously() {
    use anix_api::BookmarkList;

    const PROFILE: i64 = 887_339;
    let client = Client::new().unwrap();

    let from_list = client
        .random_from_list(PROFILE, BookmarkList::Completed)
        .await
        .expect("случайный из списка")
        .expect("список не пуст");
    // Выбор из коллекции промахивается примерно в каждом восьмом запросе:
    // сервер берёт запись, которой уже нет, и отвечает `code: 2`. Один
    // повтор делает ядро, но и он может не спасти — поэтому здесь три
    // попытки, а не одна: тест проверяет разбор, а не везение.
    let mut from_collection = None;
    for _ in 0..3 {
        from_collection = client
            .random_from_collection(510)
            .await
            .expect("случайный из коллекции");
        if from_collection.is_some() {
            break;
        }
    }
    let from_collection = from_collection.expect("три попытки подряд впустую — это уже не промах");

    assert!(from_list.id > 0);
    assert!(from_collection.id > 0);
    eprintln!(
        "из списка: {}, из коллекции: {}",
        from_list.display_title(),
        from_collection.display_title()
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn discover_hub_carries_the_whole_overview_anonymously() {
    use anix_api::HUB_FIRST_PAGE;

    // Оригинал 11 собирает «Обзор» одним `discover/hub`; отдельные
    // `discover/interesting`, `discover/discussing` и `discover/comments`
    // из него убраны. Хаб обязан отдавать те же блоки без токена.
    let client = Client::new().unwrap();
    let hub = client
        .discover_hub(HUB_FIRST_PAGE, HUB_FIRST_PAGE)
        .await
        .expect("хаб «Обзора»");

    assert!(!hub.interesting.is_empty(), "баннеры не бывают пустыми");
    assert!(
        hub.interesting.iter().any(|b| b.release_id().is_some()),
        "хотя бы один баннер ведёт на релиз"
    );
    assert!(!hub.watching.is_empty(), "«Смотрят» не бывает пустым");
    assert!(!hub.discussing.is_empty(), "«Обсуждают» не бывает пустым");
    assert!(!hub.collections.is_empty(), "коллекции недели есть всегда");
    assert!(!hub.comments.is_empty(), "комментарии недели есть всегда");
    assert!(
        hub.recommendations.is_empty(),
        "без токена рекомендаций нет — и это пустой список, а не отказ"
    );
    for comment in &hub.comments {
        assert!(
            comment
                .release
                .as_ref()
                .is_some_and(|release| release.get().is_some()),
            "комментарий {} остался без релиза: обратная ссылка не раскрыта",
            comment.id
        );
    }

    // Блоки хаба — те же, что у отдельных эндпоинтов, пока те отвечают.
    // Баннеры сервер тасует, поэтому сверяем их набором.
    let ids = |list: &[Release]| list.iter().map(|r| r.id).collect::<Vec<_>>();
    if let Ok(old) = client.discussing().await {
        assert_eq!(ids(&old), ids(&hub.discussing), "«Обсуждают» разошлось");
    }
    if let Ok(old) = client.watching_now(0).await {
        assert_eq!(ids(&old.content), ids(&hub.watching), "«Смотрят» разошлось");
    }

    eprintln!(
        "хаб: баннеров {}, смотрят {}, обсуждают {}, коллекций {} (стр. {} из {}), комментариев {}, рекомендаций {} (стр. {})",
        hub.interesting.len(),
        hub.watching.len(),
        hub.discussing.len(),
        hub.collections.len(),
        hub.collections_page,
        hub.collections_page_count,
        hub.comments.len(),
        hub.recommendations.len(),
        hub.recommendations_page,
    );
}

#[tokio::test]
#[ignore = "требует сети"]
async fn watched_marks_need_a_token() {
    // `episode/watched` — личный: анонимно `code: 401`, и это должно
    // приезжать доменной ошибкой «нужен вход», а не падением разбора.
    // Сам ответ проверить нечем: токена в прогонах нет.
    let client = Client::new().unwrap();
    let err = client
        .watched_episodes(&[RELEASE_ID, 609])
        .await
        .expect_err("без токена отметок нет");
    assert!(
        err.is_unauthorized(),
        "ожидался отказ по токену, получено: {err}"
    );
}

/// Вход по QR, сторона «показываю код»: код выдаётся без токена, опрос
/// свежего кода отвечает «ждём», чужой секрет — «истёк».
///
/// Полную цепочку (телефон открыл ссылку, ввёл цифры, подтвердил) без
/// телефона с оригиналом 11 не проверить: `auth/qr/open` требует токена.
#[tokio::test]
#[ignore = "требует сети"]
async fn qr_sign_in_code_is_issued_anonymously() {
    use anix_api::{QR_SITE_URL, QrCode, QrStatus};

    let client = Client::new().unwrap();
    let code = client.qr_create("AnixApp (тест)").await.expect("код");
    assert_eq!(code.key.len(), 32, "длина ключа изменилась");
    assert_eq!(code.pin.len(), 4, "цифр не четыре");
    assert!(code.pin.chars().all(|c| c.is_ascii_digit()));
    assert!(code.expires_in >= 60, "срок: {}", code.expires_in);
    assert!(code.poll_interval >= 2);
    assert!(
        code.link(QR_SITE_URL)
            .starts_with("https://anixart-app.com/sign-in/qr?key=")
    );

    let status = client.qr_status(&code).await.expect("состояние");
    assert!(matches!(status, QrStatus::Waiting), "{status:?}");

    // Тот же ключ с чужим секретом сервер не отличает от устаревшего кода.
    let forged = QrCode::new(code.key.clone(), "не тот секрет", "0000", 600, 3);
    let status = client.qr_status(&forged).await.expect("состояние");
    assert!(matches!(status, QrStatus::Expired), "{status:?}");
}
