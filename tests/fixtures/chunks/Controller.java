package a;

@Path("/orders")
public class OrderController {
  // Chính sách hoàn tiền
  @GET @Path("/{id}")
  public Order get(@PathParam("id") String id) { return repo.find(id); }

  @POST
  public Response create(Order o) {
    return Response.ok().build();
  }
}
