use cordforge::{
    Result,
    bot::Bot,
    json,
    voice::{Voice, songbird::input::File},
};
#[tokio::main]
async fn main() -> Result<()> {
    let voice = Voice::default();
    let playback = voice.clone();
    let channel = std::env::var("VOICE_CHANNEL_ID").expect("missing VOICE_CHANNEL_ID");
    let guild = std::env::var("GUILD_ID").expect("missing GUILD_ID");
    let home = guild.clone();
    Bot::from_env()?.voice(voice.clone())
 .command("play","Play a local chime",move|ctx|{
 let (audio,channel,guild)=(playback.clone(),channel.clone(),home.clone());
 async move{
 if ctx.event.data["guild_id"]!=guild{return ctx.private("Wrong server.").await}
 ctx.defer(true).await?;
 let call=match audio.join(&guild,&channel).await{
 Ok(call)=>call,
 Err(e)=>{ctx.edit_reply(json!({"content":"Could not connect. Check the channel and permissions."})).await?;return Err(e)}
 };
 call.lock().await.enqueue_input(File::new("examples/chime.wav").into()).await;
 ctx.edit_reply(json!({"content":"Queued the chime."})).await
 }})
 .command("leave","Leave voice",move|ctx|{
 let (voice,guild)=(voice.clone(),guild.clone());
 async move{if ctx.event.data["guild_id"]!=guild{return ctx.private("Wrong server.").await}
 if voice.get(&guild).await.is_some(){voice.leave(&guild).await?;}
 ctx.private("Disconnected.").await}
 }).run().await
}
