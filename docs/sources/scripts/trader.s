module trader;



void main(CTrader* self)
{
  // !!! Here the trader is depicted by a human unit and a structure
  TSLRect rcBoothArea;
  TSLPoint ptBooth, pt, ptSelf;
  CMapObj* pBooth = HMO(self->m_hWorkingSpot);
  //dword dwTimeSum = 0;
  //dword dwTime;
  //dword dwStay = GetRangedRnd(120000, 180000);
  CUnit* pCustomer = 0;
  long hCustomer;

  pBooth->GetPos(&ptBooth);
  rcBoothArea.Set(&ptBooth, 50, 50);

  while (1/*dwTimeSum < dwStay*/) // the trader stays at a market for about 2 minutes RT
  {
    hCustomer = self->FindCustomer(100);
    //dwTime = GameTime();
    self->GetPos(&ptSelf);

    if (pCustomer)
    {
      TSLPoint ptCustomer;
      pCustomer->GetPos(&ptCustomer);
      self->FaceTo(&ptCustomer);
      self->Animate("advertize");
    }
    else
      rnd_switch
      {
      prob 10:
        {
          GetRandomPassablePoint2(&rcBoothArea, &pt);
          unit::MoveToXY(self, pt.x, pt.y, 0);
        }
      prob 20:
        {
          pBooth = HMO(self->m_hWorkingSpot);
          if (pBooth->GetRandomRefPoint("touch", &pt))
          {
            unit::MoveToXY(self, pt.x, pt.y, 0);
            self->Animate("touch");
          }
        }
      default: this->Sleep(1000);
      }

    //dwTimeSum += GameTime() - dwTime;
  }
};


/*
void Wander(CTraderCart* pTraderCart)
{
  // !!! Here the trader is depicted by a donkey cart
  long lRealm;
  TSLPoint ptTarget;
  CTrader* pTrader = 0;
  CMapObj* pBooth = 0;

  while (TRUE)
  {
    long hMarket;
    CMapObj* pMarket;

    // Choose a realm and a trading location:
    lRealm = pTraderCart->ChooseNextRealm();
    
    hMarket = pTraderCart->ChooseTradeLocation(lRealm);
    if (!hMarket) { this->Sleep(5000); continue; }

    pMarket = HMO(hMarket);
    if (!pMarket) { this->Sleep(5000); continue; }

    pMarket->GetPos(&ptTarget);
    
    // Go there:
    if (MSR_ARRIVED != unit::MoveToXY(pTraderCart, ptTarget.x, ptTarget.y, 512))
    {
      yield;
      continue;
    }

    // Choose where exactly to deploy the cart near the trading location:
    if (!pTraderCart->ChooseBoothLocation(hMarket, &ptTarget)) { yield; continue; }

    if (!pTraderCart->ChooseBoothLocation(hMarket, &ptTarget)) { yield; continue; }
    if (!pTraderCart->LockBoothLocation(&ptTarget)) { yield; continue; }
    
    // Move there and try to actually deploy the cart (build a booth and spawn a trader unit):
    unit::MoveToXY(pTraderCart, ptTarget.x, ptTarget.y, 0);
    if (!pTraderCart->Deploy(&ptTarget)) { yield; continue; }

    // Trade:
    pTrader = HMO(pTraderCart->m_hTrader);
    Trade(pTrader);

    // Pack up:
    pBooth = HMO(pTraderCart->m_hBooth);
    pBooth->Show(0);
    pTraderCart->Show(1);

    pTrader = HMO(pTraderCart->m_hTrader);
    if (pTrader)
      unit::MoveToXY(pTrader, ptTarget.x, ptTarget.y, 15);

    pTraderCart->PackUp();
  }
};
*/