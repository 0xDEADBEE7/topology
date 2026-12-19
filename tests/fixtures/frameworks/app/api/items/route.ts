export async function GET(request: Request) {
  const id = new URL(request.url).searchParams.get('id');
  return id ? Response.json({ id }) : new Response(null, { status: 400 });
}
