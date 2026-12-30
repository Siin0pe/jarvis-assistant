use jarvis_protocol::Sky;

use super::{OpenMeteo, REFRESH_MS, Timestamp, Turn, Watch};
use crate::test_server::Server;

const START: u64 = 1_796_112_000_000;

fn watch(server: &Server, city: &str) -> Watch {
    Watch::new(OpenMeteo::new(server.config()).unwrap(), city)
}

fn at(ms: u64) -> Timestamp {
    Timestamp::new(START + ms)
}

fn read_at(turn: &Turn) -> u64 {
    match turn {
        Turn::Reading(reading) => reading.read_at_ms.get() - START,
        other => panic!("expected a reading, got {other:?}"),
    }
}

#[tokio::test]
async fn reads_the_city_then_again_after_a_quarter_hour() {
    let server = Server::start().await;
    let mut watch = watch(&server, " Lyon ");
    let Turn::Reading(reading) = watch.turn(at(0)).await else {
        panic!("expected a reading")
    };
    assert_eq!(
        (reading.place.as_str(), reading.temperature_c, reading.sky),
        ("Lyon, France", 4, Sky::Overcast)
    );
    assert_eq!(read_at(&watch.turn(at(REFRESH_MS - 1)).await), 0);
    assert_eq!(server.requests().len(), 2);
    assert_eq!(read_at(&watch.turn(at(REFRESH_MS)).await), REFRESH_MS);
    // The place is asked once.
    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    assert!(requests[0].contains("name=Lyon&"), "{}", requests[0]);
    assert!(requests[2].contains("latitude=45.7"), "{}", requests[2]);
}

#[tokio::test]
async fn without_network_nothing_is_made_up() {
    let server = Server::start().await;
    server.answer_status("503 Service Unavailable");
    let mut watch = watch(&server, "Lyon");
    assert_eq!(watch.turn(at(0)).await, Turn::Nothing);
    server.answer_status("200 OK");
    assert_eq!(read_at(&watch.turn(at(60_000)).await), 60_000);
}

#[tokio::test]
async fn a_read_that_fails_keeps_the_old_time_so_the_screen_can_drop_it() {
    let server = Server::start().await;
    let mut watch = watch(&server, "Lyon");
    watch.turn(at(0)).await;
    server.answer_status("503 Service Unavailable");
    assert_eq!(read_at(&watch.turn(at(4 * REFRESH_MS)).await), 0);
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let server = Server::start().await;
    server.answer_status("302 Found\r\nLocation: /elsewhere");
    let mut watch = watch(&server, "Lyon");
    assert_eq!(watch.turn(at(0)).await, Turn::Nothing);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_city_shared_by_several_places_lists_them_without_choosing_one() {
    let server = Server::start().await;
    server.find_several();
    let mut watch = watch(&server, "Saint-Denis");
    assert_eq!(
        watch.turn(at(0)).await,
        Turn::SeveralCities(vec![
            "Saint-Denis, La Réunion, France".to_owned(),
            "Saint-Denis, Île-de-France, France".to_owned()
        ])
    );
    assert_eq!(watch.turn(at(REFRESH_MS)).await, Turn::Nothing);
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].contains("name=Saint-Denis&"), "{}", requests[0]);
    assert!(requests[0].contains("count=5"), "{}", requests[0]);
}

#[tokio::test]
async fn an_unknown_city_is_said_once_and_asked_no_more() {
    let server = Server::start().await;
    server.find_no_place();
    let mut watch = watch(&server, "Nulle-Part");
    assert_eq!(watch.turn(at(0)).await, Turn::UnknownCity);
    assert_eq!(watch.turn(at(REFRESH_MS)).await, Turn::Nothing);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn a_blank_city_asks_nothing() {
    let server = Server::start().await;
    let mut watch = watch(&server, "  ");
    assert_eq!(watch.turn(at(0)).await, Turn::Nothing);
    assert_eq!(server.requests(), Vec::<String>::new());
}
