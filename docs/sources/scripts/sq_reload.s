module sq_reload;

CSquad *g_pSquad;

int exit()
{
  if (g_pSquad) {
    g_pSquad->SetTent((CMapObj *) 0);
    g_pSquad = (CSquad *) 0;
  }
};

int main(CSquad *psq, long hTent)
{
  TSL3DPoint ptOrg;
  long lRange, lDist, res;
  CMapObj *pTent;

  g_pSquad = psq;
  if (!psq) return 0;
  pTent = HMO(hTent);
  if (!pTent) return 0;
  psq->SetTent(pTent);
  psq->Get3DPos(&ptOrg);
  lRange = GetIntDistance(MOH(psq), hTent);
  psq->SetUnitsScript("u_march");
  while (1) {
    if (lRange > 300) {
      lDist = GetIntDistance(MOH(psq), hTent);
      if (lDist <= 300) {
        lRange = lDist;
        psq->Get3DPos(&ptOrg);
      }
    }
    if (psq->NearTent()) {
      psq->SetStatusID(SQ_DEPLOYED);
      this->Sleep(6000);
      psq->RefillArrows();
   	  psq->SetTent((CMapObj *) 0);
	  g_pSquad = (CSquad *) 0;
      sq_move::main(psq, ptOrg.x, ptOrg.y, ptOrg.z, 0);
      return 0;
    } else {
      psq->SetStatusID(SQ_CAMPING);
      res = psq->March(this, 1000);
      if (res >= MSR_ARRIVED)
        this->Sleep(1000);
    }
  }
  return 0;
};
