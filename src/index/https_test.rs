use std::time::Duration;

use crate::index::https::{HttpsClient, REFUSED};
use crate::index::{Download, Downloaded};

#[test]
fn the_real_client_refuses_to_run_in_a_test() {
    let client = HttpsClient::new(Duration::from_secs(1), Duration::from_secs(1));
    for etag in [None, Some("\"e1\"")] {
        assert_eq!(
            client.download("https://www.sac-home.org/knapsac/index.toml", etag),
            Downloaded::Failed(REFUSED.to_string())
        );
    }
}
