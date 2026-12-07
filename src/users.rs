use crate::utils::{
	Appdata,
	User,
	UpdateUser,
	NewUser
};
use crate::email::schedule_email;
use actix_web::{
	get,
	web,
	HttpResponse,
	Responder,
	http::StatusCode
};
use handlebars::Handlebars;
use tokio_cron_scheduler::JobScheduler;
use uuid::Uuid;
use serde_json::json;
use sqlx::{ Row, sqlite };


async fn get_uuid(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>, email: String, time: String) -> Option<String> {
	let cron_uuid = schedule_email(data, scheduler, email.clone(), time);
	match cron_uuid.await {
		Ok(user_id) => {
			println!("[+] scheduled recurring email for {}, uuid:{}", &email, &user_id);
			let user_id: Uuid = user_id;
			return Some(user_id.to_string())
		},
		Err(err) => {
			println!("[+] failed to schedule recurring email for {}, {}", &email, err);
			return None
	}}
}

// ######## UPDATING USER PROFILES ########
#[actix_web::get("/new_user")]
pub async fn new_user(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>, request: web::Query<NewUser>) -> impl Responder {
	let query = request.into_inner();
	
	let uuid = get_uuid(data.clone(), scheduler, query.email.clone(), query.time.clone()).await;
	if uuid.is_none() { return web::Redirect::to("/contact_info"); }
	let user_id = uuid.unwrap();
	
	sqlx::query("INSERT INTO profiles (time, name, email, user_id) VALUES (?, ?, ?, ?)")	
		.bind(&query.time)
		.bind(&query.name)
		.bind(&query.email)
		.bind(&user_id)
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
			
	println!("[+] New user created: {}, id:{}", &query.name, &user_id);	
	web::Redirect::to(format!("/contact_info/{}", user_id))
}

#[actix_web::get("/create_user")]
pub async fn create_user(data: web::Data<Appdata>) -> HttpResponse {
	HttpResponse::build(StatusCode::OK)
		.content_type("text/html; charset=utf-8")
		.body(include_str!("new_user.hbs"))
}

#[actix_web::get("/update_user")]
pub async fn update_user(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>, request: web::Query<UpdateUser>) -> impl Responder {
	let query = request.into_inner();
	
	let current_id = Uuid::parse_str(&query.user_id).unwrap();
	match scheduler.remove(&current_id).await {
		Ok(()) => { println!("[+] removed reccuring email event for uuid: {}", &current_id); },
		Err(e) => {
			println!("[-] failed to remove recurring email event for user: {}", e);
			web::Redirect::to("/contact_info");
	}};
	
	let new_uuid = get_uuid(data.clone(), scheduler, query.email.clone(), query.time.clone()).await;
	if new_uuid.is_none() { return web::Redirect::to("/contact_info"); }
	let new_user_id = new_uuid.unwrap();
	
	sqlx::query("UPDATE profiles SET time=?, name=?, email=?, user_id=? WHERE user_id=?")	
		.bind(&query.time)
		.bind(&query.name)
		.bind(&query.email)
		.bind(&new_user_id)
		.bind(&query.user_id)
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
			
	println!("[+] Updating user: {}, id:{}", &query.name, &new_user_id);	
	web::Redirect::to(format!("/contact_info/{}", &new_user_id))
}

#[actix_web::get("/delete_user/{uuid}")]
pub async fn delete_user(data: web::Data<Appdata>, scheduler: web::Data<JobScheduler>, path: web::Path<String>) -> impl Responder {
	let uuid = path.into_inner();
	
	let current_id = Uuid::parse_str(&uuid).unwrap();
	match scheduler.remove(&current_id).await {
		Ok(()) =>  { println!("[+] removed reccuring email event for uuid: {}", &current_id); },
		Err(e) => {
			println!("[-] failed to remove recurring email event for user: {}", e);
			web::Redirect::to("/contact_info");
	}};
	
	let user_row: Option<sqlite::SqliteRow> = sqlx::query("DELETE FROM profiles WHERE user_id=?")
		.bind(&uuid)
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
	println!("[+] user profile uuid:{} deleted", uuid);
	scheduler.remove(&Uuid::parse_str(&uuid).unwrap()).await;
	println!("[+] recurring email task for uuid:{} cancelled", uuid);
	
	web::Redirect::to("/contact_info")
}

// ########## DASHBOARD CONTACT INFO PAGE ########
#[actix_web::get("/contact_info")]
pub async fn contact_info_nopath(data: web::Data<Appdata>) -> impl Responder {
	let uuids: Vec<sqlite::SqliteRow> = sqlx::query("SELECT user_id FROM profiles")
		.fetch_all(&data.db_pool)
		.await
		.unwrap();
	
	if uuids.len() == 0 { return web::Redirect::to("/create_user"); }
	let first_uuid: String = uuids[0].try_get("user_id").unwrap();
	web::Redirect::to(format!("/contact_info/{}", first_uuid))
}

#[actix_web::get("/contact_info/{uuid}")]
pub async fn contact_info(data: web::Data<Appdata>, path: web::Path<String>) -> HttpResponse {
	let uuid = path.into_inner();
	
	let user_query: Option<sqlite::SqliteRow> = sqlx::query("SELECT * FROM profiles WHERE user_id=?")
		.bind(uuid.clone())
		.fetch_optional(&data.db_pool)
		.await
		.unwrap();
	
	if user_query.is_none() {
		println!("[-] user {} not found in the database", uuid);
		return HttpResponse::build(StatusCode::OK).into();
	}
	
	let all_users: Vec<User> = sqlx::query("SELECT name, user_id FROM profiles")
		.fetch_all(&data.db_pool)
		.await
		.unwrap()
		.into_iter()
		.map(|row| User::from_row(row))
		.collect();
	
	println!("[+] Loading user {}", uuid);
	let selected_user = user_query.unwrap();
	
	let mut page_data = json!({
		"users": all_users,
		"selected_user": User::from_row(selected_user)
	});
	
	let mut handlebars = Handlebars::new();
	handlebars.register_template_string("contact_info", include_str!("contact_info.hbs"));
	let rendered_page = handlebars.render("contact_info", &page_data).unwrap();

	HttpResponse::build(StatusCode::OK)
		.content_type("text/html; charset=utf-8")
		.body(rendered_page)
}
