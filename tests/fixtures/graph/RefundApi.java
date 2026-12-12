package a;
import jakarta.ws.rs.*;
import a.RefundService;
import java.util.List;
import a.util.*;
@Path(Uris.ROOT)
public class RefundApi {
  private RefundService refundService;
  @POST @Path("/{refundId}/")
  public void create(String refundId) { refundService.create(refundId); this.refundService.audit(); }
  @GET
  public void list() { helper(); }
  @GET @PUT @Path(Uris.SUB)
  void multi() {}
  @DELETE @Path("x" + Uris.ROOT)
  void weird() {}
  @Path(value = "/v", name = "n") @HEAD void head() {}
  class Inner { @OPTIONS void opt() { new Helper(); } }
}
